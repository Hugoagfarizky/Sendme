//! The LAN HTTP server phones send to (PRD §6).

use std::collections::{HashMap, HashSet};
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path as UrlPath, Request, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::auth;
use crate::events::{Event, EventSink, FileStatus};
use crate::sanitize;
use crate::storage::{self, Existing};

/// Header carrying the access key on every `/api/*` request.
pub const KEY_HEADER: &str = "x-sendme-key";
/// Header carrying the phone's display name (percent-encoded UTF-8).
pub const DEVICE_HEADER: &str = "x-sendme-device";

const MAX_FILES_PER_BATCH: usize = 20_000;
const MAX_ID_LEN: usize = 64;
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// Settings the server reads on every request, so they can change while it runs.
#[derive(Debug, Clone)]
pub struct ReceiverConfig {
    pub key: String,
    pub save_root: PathBuf,
    pub laptop_name: String,
}

/// Shared state behind the server.
pub struct Receiver {
    config: RwLock<ReceiverConfig>,
    pairing: Mutex<Pairing>,
    batches: Mutex<HashMap<String, Arc<Batch>>>,
    /// Final paths other uploads are about to rename into.
    reserved: Mutex<HashSet<PathBuf>>,
    events: EventSink,
}

struct Pairing {
    code: String,
    failures: u32,
}

impl Receiver {
    pub fn new(config: ReceiverConfig, events: EventSink) -> Arc<Self> {
        Arc::new(Self {
            config: RwLock::new(config),
            pairing: Mutex::new(Pairing { code: auth::new_pair_code(), failures: 0 }),
            batches: Mutex::new(HashMap::new()),
            reserved: Mutex::new(HashSet::new()),
            events,
        })
    }

    pub fn config(&self) -> ReceiverConfig {
        self.config.read().expect("config lock").clone()
    }

    pub fn update_config(&self, update: impl FnOnce(&mut ReceiverConfig)) {
        update(&mut self.config.write().expect("config lock"));
    }

    /// The 6-digit code a person can type instead of scanning (shown on the laptop).
    pub fn pair_code(&self) -> String {
        self.pairing.lock().expect("pairing lock").code.clone()
    }

    /// Replace the pairing code and tell the UI.
    pub fn new_pair_code(&self) -> String {
        let code = {
            let mut pairing = self.pairing.lock().expect("pairing lock");
            pairing.code = auth::new_pair_code();
            pairing.failures = 0;
            pairing.code.clone()
        };
        self.emit(Event::PairCodeChanged { code: code.clone() });
        code
    }

    fn emit(&self, event: Event) {
        (self.events)(event);
    }

    fn batch(&self, id: &str) -> Result<Arc<Batch>, ApiError> {
        self.batches
            .lock()
            .expect("batches lock")
            .get(id)
            .cloned()
            .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "batch_not_found", "This transfer is no longer open."))
    }
}

struct Batch {
    id: String,
    folder: String,
    dir: PathBuf,
    save_root: PathBuf,
    /// Grows when the phone adds more files while the batch is running.
    files: Mutex<HashMap<String, Arc<ManifestFile>>>,
    cancelled: AtomicBool,
    progress: Mutex<BatchProgress>,
}

struct ManifestFile {
    name: String,
    dirs: Vec<String>,
    size: u64,
    last_modified_ms: Option<i64>,
}

#[derive(Default)]
struct BatchProgress {
    done: HashMap<String, (FileStatus, String)>,
    active: HashSet<String>,
    failed: HashSet<String>,
}

impl Batch {
    fn target(&self, file: &ManifestFile) -> PathBuf {
        storage::target_path(&self.dir, &file.dirs, &file.name)
    }

    fn display_path(&self, path: &Path) -> String {
        path.strip_prefix(&self.save_root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }

    fn file(&self, id: &str) -> Option<Arc<ManifestFile>> {
        self.files.lock().expect("files lock").get(id).cloned()
    }

    /// Which of `files` are already on the laptop, and how many bytes the rest need.
    fn plan(&self, files: &[(String, Arc<ManifestFile>)]) -> Plan {
        let mut plan = Plan::default();
        for (id, file) in files {
            let target = self.target(file);
            if storage::check_existing(&target, file.size) == Existing::SameSize {
                plan.skip.push((id.clone(), self.display_path(&target)));
                plan.skip_bytes += file.size;
            } else {
                plan.needed += file.size;
            }
        }
        plan.skip.sort();
        plan
    }

    /// Add planned files to the batch; skipped ones count as done straight away.
    /// Refuses ids already in the batch (two "Send more" calls racing).
    fn admit(&self, files: Vec<(String, Arc<ManifestFile>)>, plan: &Plan) -> Result<(), ApiError> {
        {
            let mut current = self.files.lock().expect("files lock");
            if files.iter().any(|(id, _)| current.contains_key(id)) {
                return Err(ApiError::bad_request("duplicate_file_id", "Some of these files were already added."));
            }
            current.extend(files);
        }
        let mut progress = self.progress.lock().expect("progress lock");
        for (id, path) in &plan.skip {
            progress.done.insert(id.clone(), (FileStatus::Skipped, path.clone()));
        }
        Ok(())
    }
}

#[derive(Default)]
struct Plan {
    /// File id and display path of files already on the laptop.
    skip: Vec<(String, String)>,
    skip_bytes: u64,
    needed: u64,
}

impl Plan {
    fn skip_ids(&self) -> Vec<String> {
        self.skip.iter().map(|(id, _)| id.clone()).collect()
    }
}

/// Validate and clean a phone's file list. `taken` holds ids already in the batch.
fn parse_files(
    new: Vec<NewFile>,
    taken: &HashMap<String, Arc<ManifestFile>>,
) -> Result<Vec<(String, Arc<ManifestFile>)>, ApiError> {
    let mut seen = HashSet::with_capacity(new.len());
    let mut out = Vec::with_capacity(new.len());
    for file in new {
        if file.id.is_empty() || file.id.len() > MAX_ID_LEN {
            return Err(ApiError::bad_request("bad_file_id", "Every file needs a short id."));
        }
        if taken.contains_key(&file.id) || !seen.insert(file.id.clone()) {
            return Err(ApiError::bad_request("duplicate_file_id", format!("File id {} appears twice.", file.id)));
        }
        let entry = ManifestFile {
            name: sanitize::file_name(&file.name),
            dirs: sanitize::dir_components(file.dir.as_deref().unwrap_or("")),
            size: file.size,
            last_modified_ms: file.last_modified,
        };
        out.push((file.id, Arc::new(entry)));
    }
    Ok(out)
}

/// Free space on the save drive, refusing when `needed` doesn't fit.
fn check_space(save_root: &Path, needed: u64) -> Result<Option<u64>, ApiError> {
    std::fs::create_dir_all(save_root).map_err(ApiError::io)?;
    let free_bytes = fs4::available_space(save_root).ok();
    if let Some(free) = free_bytes {
        if needed > free {
            return Err(ApiError::new(
                StatusCode::INSUFFICIENT_STORAGE,
                "not_enough_space",
                format!("The laptop needs {} more free space for these files.", human_bytes(needed - free)),
            ));
        }
    }
    Ok(free_bytes)
}

// ---------------------------------------------------------------- errors

#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code, message: message.into() }
    }

    fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }

    fn io(err: io::Error) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, "disk_error", format!("The laptop could not save the file: {err}"))
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = Json(serde_json::json!({ "error": self.code, "message": self.message }));
        (self.status, body).into_response()
    }
}

// ---------------------------------------------------------------- router

/// The full router, without a listener (tests drive it directly).
pub fn router(receiver: Arc<Receiver>) -> Router {
    let api = Router::new()
        .route("/hello", get(hello))
        .route("/batches", post(create_batch))
        .route("/batches/{batch_id}", axum::routing::delete(cancel_batch))
        .route("/batches/{batch_id}/finish", post(finish_batch))
        .route("/batches/{batch_id}/files", post(add_files))
        .route("/batches/{batch_id}/files/{file_id}", put(upload_file))
        .layer(middleware::from_fn_with_state(receiver.clone(), require_key))
        // Manifests for big albums are larger than axum's 2 MB default.
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024));

    Router::new()
        .route("/api/pair", post(pair))
        .nest("/api", api)
        .fallback(get(phone_page))
        .with_state(receiver)
}

/// A server listening on the LAN.
pub struct RunningServer {
    pub port: u16,
    shutdown: Option<oneshot::Sender<()>>,
}

impl RunningServer {
    pub fn stop(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

/// Listen on all IPv4 interfaces at `preferred_port`, or the next free port
/// in the fallback range (PRD F-01).
pub async fn start(receiver: Arc<Receiver>, preferred_port: u16) -> io::Result<RunningServer> {
    let mut last_error = None;
    for port in crate::candidate_ports(preferred_port) {
        match TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await {
            Ok(listener) => {
                let port = listener.local_addr()?.port();
                let (tx, rx) = oneshot::channel::<()>();
                let app = router(receiver).into_make_service_with_connect_info::<SocketAddr>();
                tokio::spawn(async move {
                    let _ = axum::serve(listener, app)
                        .with_graceful_shutdown(async {
                            let _ = rx.await;
                        })
                        .await;
                });
                return Ok(RunningServer { port, shutdown: Some(tx) });
            }
            Err(err) => last_error = Some(err),
        }
    }
    Err(last_error.unwrap_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "no free port")))
}

async fn require_key(State(receiver): State<Arc<Receiver>>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(KEY_HEADER)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let expected = receiver.config().key;
    if !auth::secrets_match(given, &expected) {
        return ApiError::new(
            StatusCode::UNAUTHORIZED,
            "bad_key",
            "This phone isn't paired. Scan the QR code or type the code shown on the laptop.",
        )
        .into_response();
    }
    next.run(request).await
}

fn client_ip(request_extensions: &axum::http::Extensions) -> String {
    request_extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip().to_string())
        .unwrap_or_default()
}

fn device_name(headers: &HeaderMap) -> String {
    let raw = headers.get(DEVICE_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("");
    let decoded = percent_encoding::percent_decode_str(raw).decode_utf8_lossy();
    clean_device(&decoded)
}

fn clean_device(raw: &str) -> String {
    let name: String = raw.trim().chars().filter(|c| !c.is_control()).take(60).collect();
    if name.is_empty() { "Phone".to_string() } else { name }
}

// ---------------------------------------------------------------- handlers

/// The phone page, built by `npm run build:phone` into `phone/dist`. Debug
/// builds read it from disk on every request; release builds embed it.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../phone/dist/"]
#[allow_missing = true]
struct PhoneAssets;

const PAGE_CSP: &str = "default-src 'self'; img-src 'self' data: blob:; style-src 'self'; \
                        connect-src 'self'; manifest-src 'self'; frame-ancestors 'none'";

async fn phone_page(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match PhoneAssets::get(path) {
        Some(file) => {
            // Hashed bundles never change; everything else is checked every time
            // so a phone never keeps an old page after an update.
            let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
            (
                [
                    (header::CONTENT_TYPE, file.metadata.mimetype().to_string()),
                    (header::CACHE_CONTROL, cache.to_string()),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
                    (header::CONTENT_SECURITY_POLICY, PAGE_CSP.to_string()),
                ],
                file.data,
            )
                .into_response()
        }
        None if path == "index.html" => Html(
            "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width'>\
             <title>Sendme</title><body style='font-family:system-ui;padding:24px'>\
             <h1>Sendme</h1><p>The phone page hasn't been built. Run <code>npm run build:phone</code>.</p>",
        )
        .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(Deserialize)]
struct PairRequest {
    code: String,
    #[serde(default)]
    device: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PairResponse {
    key: String,
    laptop_name: String,
}

async fn pair(State(receiver): State<Arc<Receiver>>, request: Request) -> Result<Json<PairResponse>, ApiError> {
    let ip = client_ip(request.extensions());
    let body = axum::body::to_bytes(request.into_body(), 4096)
        .await
        .map_err(|_| ApiError::bad_request("bad_request", "Request too large."))?;
    let PairRequest { code, device } = serde_json::from_slice(&body)
        .map_err(|_| ApiError::bad_request("bad_request", "Expected {\"code\": \"123456\"}."))?;
    let typed = auth::normalise_code(&code);

    let (ok, rotated) = {
        let mut pairing = receiver.pairing.lock().expect("pairing lock");
        if auth::secrets_match(&typed, &pairing.code) {
            // One code, one phone: the next phone gets a fresh code.
            pairing.code = auth::new_pair_code();
            pairing.failures = 0;
            (true, Some(pairing.code.clone()))
        } else {
            pairing.failures += 1;
            if pairing.failures >= auth::MAX_PAIR_FAILURES {
                pairing.code = auth::new_pair_code();
                pairing.failures = 0;
                (false, Some(pairing.code.clone()))
            } else {
                (false, None)
            }
        }
    };
    if let Some(code) = rotated {
        receiver.emit(Event::PairCodeChanged { code });
    }
    if !ok {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "wrong_code",
            "That code doesn't match. Check the 6-digit code on the laptop.",
        ));
    }

    let config = receiver.config();
    receiver.emit(Event::DevicePaired { device: clean_device(&device), ip });
    Ok(Json(PairResponse { key: config.key, laptop_name: config.laptop_name }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HelloResponse {
    laptop_name: String,
    version: &'static str,
}

async fn hello(State(receiver): State<Arc<Receiver>>, request: Request) -> Json<HelloResponse> {
    let device = device_name(request.headers());
    let ip = client_ip(request.extensions());
    receiver.emit(Event::DeviceSeen { device, ip });
    Json(HelloResponse { laptop_name: receiver.config().laptop_name, version: env!("CARGO_PKG_VERSION") })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewBatch {
    #[serde(default)]
    device: String,
    album: Option<String>,
    files: Vec<NewFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewFile {
    id: String,
    name: String,
    /// Subfolder inside the album, without the file name ("Day 1/Morning").
    #[serde(default)]
    dir: Option<String>,
    size: u64,
    last_modified: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchCreated {
    batch_id: String,
    folder: String,
    skip: Vec<String>,
    free_bytes: Option<u64>,
}

async fn create_batch(
    State(receiver): State<Arc<Receiver>>,
    payload: Result<Json<NewBatch>, JsonRejection>,
) -> Result<Json<BatchCreated>, ApiError> {
    let Json(request) = payload.map_err(|rejection| {
        ApiError::new(rejection.status(), "bad_manifest", format!("The file list couldn't be read: {}", rejection.body_text()))
    })?;
    if request.files.is_empty() {
        return Err(ApiError::bad_request("no_files", "Choose at least one photo or video."));
    }
    if request.files.len() > MAX_FILES_PER_BATCH {
        return Err(ApiError::bad_request(
            "too_many_files",
            format!("Send at most {MAX_FILES_PER_BATCH} files at once."),
        ));
    }

    let config = receiver.config();
    let device = clean_device(&request.device);
    let today = chrono::Local::now().date_naive();
    let folder = storage::batch_folder_name(request.album.as_deref(), &device, today);
    let dir = config.save_root.join(&folder);

    let files = parse_files(request.files, &HashMap::new())?;
    let batch_id = auth::new_key()[..12].to_string();
    let batch = Batch {
        id: batch_id.clone(),
        folder: folder.clone(),
        dir,
        save_root: config.save_root.clone(),
        files: Mutex::new(HashMap::new()),
        cancelled: AtomicBool::new(false),
        progress: Mutex::new(BatchProgress::default()),
    };
    let plan = batch.plan(&files);
    let free_bytes = check_space(&config.save_root, plan.needed)?;

    let file_count = files.len();
    let total_bytes = files.iter().map(|(_, f)| f.size).sum();
    batch.admit(files, &plan)?;
    let dir = batch.dir.to_string_lossy().into_owned();
    receiver.batches.lock().expect("batches lock").insert(batch_id.clone(), Arc::new(batch));
    receiver.emit(Event::BatchStarted {
        batch_id: batch_id.clone(),
        device,
        folder: folder.clone(),
        dir,
        file_count,
        total_bytes,
        skip_count: plan.skip.len(),
        skip_bytes: plan.skip_bytes,
    });

    let skip = plan.skip_ids();
    Ok(Json(BatchCreated { batch_id, folder, skip, free_bytes }))
}

#[derive(Deserialize)]
struct MoreFiles {
    files: Vec<NewFile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FilesAdded {
    skip: Vec<String>,
    free_bytes: Option<u64>,
}

/// "Send more": the phone adds files to a batch that is still sending, so they
/// land in the same album and the laptop keeps showing one transfer.
async fn add_files(
    State(receiver): State<Arc<Receiver>>,
    UrlPath(batch_id): UrlPath<String>,
    payload: Result<Json<MoreFiles>, JsonRejection>,
) -> Result<Json<FilesAdded>, ApiError> {
    let Json(request) = payload.map_err(|rejection| {
        ApiError::new(rejection.status(), "bad_manifest", format!("The file list couldn't be read: {}", rejection.body_text()))
    })?;
    if request.files.is_empty() {
        return Err(ApiError::bad_request("no_files", "Choose at least one photo or video."));
    }
    let batch = receiver.batch(&batch_id)?;
    if batch.cancelled.load(Ordering::SeqCst) {
        return Err(cancelled());
    }

    let files = {
        let current = batch.files.lock().expect("files lock");
        if current.len() + request.files.len() > MAX_FILES_PER_BATCH {
            return Err(ApiError::bad_request(
                "too_many_files",
                format!("Send at most {MAX_FILES_PER_BATCH} files at once."),
            ));
        }
        parse_files(request.files, &current)?
    };
    let plan = batch.plan(&files);
    let free_bytes = check_space(&batch.save_root, plan.needed)?;

    let added_files = files.len();
    let added_bytes = files.iter().map(|(_, f)| f.size).sum();
    batch.admit(files, &plan)?;
    receiver.emit(Event::BatchGrown {
        batch_id,
        added_files,
        added_bytes,
        skip_count: plan.skip.len(),
        skip_bytes: plan.skip_bytes,
    });

    Ok(Json(FilesAdded { skip: plan.skip_ids(), free_bytes }))
}

#[derive(Serialize)]
struct UploadResult {
    status: FileStatus,
    path: String,
}

async fn upload_file(
    State(receiver): State<Arc<Receiver>>,
    UrlPath((batch_id, file_id)): UrlPath<(String, String)>,
    headers: HeaderMap,
    body: Body,
) -> Result<Json<UploadResult>, ApiError> {
    let batch = receiver.batch(&batch_id)?;
    if batch.cancelled.load(Ordering::SeqCst) {
        return Err(cancelled());
    }
    let file = batch
        .file(&file_id)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "file_not_found", "This file isn't part of the transfer."))?;

    {
        let mut progress = batch.progress.lock().expect("progress lock");
        if let Some((status, path)) = progress.done.get(&file_id) {
            return Ok(Json(UploadResult { status: *status, path: path.clone() }));
        }
        if !progress.active.insert(file_id.clone()) {
            return Err(ApiError::new(StatusCode::CONFLICT, "already_uploading", "This file is already being sent."));
        }
        progress.failed.remove(&file_id);
    }

    let result = receive_file(&receiver, &batch, &file_id, &file, &headers, body).await;

    let mut progress = batch.progress.lock().expect("progress lock");
    progress.active.remove(&file_id);
    match result {
        Ok((status, path)) => {
            progress.done.insert(file_id.clone(), (status, path.clone()));
            drop(progress);
            receiver.emit(Event::FileDone {
                batch_id: batch.id.clone(),
                file_id,
                status,
                path: path.clone(),
                size: file.size,
            });
            Ok(Json(UploadResult { status, path }))
        }
        Err(err) => {
            progress.failed.insert(file_id.clone());
            drop(progress);
            receiver.emit(Event::FileFailed {
                batch_id: batch.id.clone(),
                file_id,
                name: file.name.clone(),
                size: file.size,
                reason: err.message.clone(),
            });
            Err(err)
        }
    }
}

fn cancelled() -> ApiError {
    ApiError::new(StatusCode::CONFLICT, "cancelled", "This transfer was cancelled.")
}

/// Stream one request body to a part file, then move it into place.
async fn receive_file(
    receiver: &Receiver,
    batch: &Batch,
    file_id: &str,
    file: &ManifestFile,
    headers: &HeaderMap,
    body: Body,
) -> Result<(FileStatus, String), ApiError> {
    let announced = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
        .ok_or_else(|| ApiError::new(StatusCode::LENGTH_REQUIRED, "length_required", "Content-Length is required."))?;
    if announced != file.size {
        return Err(ApiError::bad_request(
            "size_mismatch",
            format!("Expected {} bytes but the upload announces {announced}.", file.size),
        ));
    }

    let target = batch.target(file);
    if storage::check_existing(&target, file.size) == Existing::SameSize {
        return Ok((FileStatus::Skipped, batch.display_path(&target)));
    }
    let parent = target.parent().unwrap_or(&batch.dir).to_path_buf();
    tokio::fs::create_dir_all(&parent).await.map_err(ApiError::io)?;

    let part = parent.join(format!("{}.{}.sendme-part", file.name, &auth::new_key()[..6]));
    let outcome = write_part(receiver, batch, file_id, file, &part, body).await;
    if let Err(err) = outcome {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err);
    }

    // Keep the phone's date so the laptop's gallery sorts files correctly (F-22).
    if let Some(ms) = file.last_modified_ms.filter(|ms| *ms > 0) {
        let modified = std::time::UNIX_EPOCH + Duration::from_millis(ms as u64);
        if let Ok(handle) = std::fs::OpenOptions::new().write(true).open(&part) {
            let _ = handle.set_times(std::fs::FileTimes::new().set_modified(modified));
        }
    }

    // Pick the final name and rename while holding the reservation lock, so two
    // uploads of different files with the same name never claim the same path.
    let placed = {
        let reserved = receiver.reserved.lock().expect("reserved lock");
        if storage::check_existing(&target, file.size) == Existing::SameSize {
            Ok(None)
        } else {
            let final_path = storage::free_path(&target, |p| reserved.contains(p));
            std::fs::rename(&part, &final_path).map(|_| Some(final_path))
        }
    };
    match placed {
        Ok(Some(final_path)) => Ok((FileStatus::Saved, batch.display_path(&final_path))),
        Ok(None) => {
            let _ = tokio::fs::remove_file(&part).await;
            Ok((FileStatus::Skipped, batch.display_path(&target)))
        }
        Err(err) => {
            let _ = tokio::fs::remove_file(&part).await;
            Err(ApiError::io(err))
        }
    }
}

async fn write_part(
    receiver: &Receiver,
    batch: &Batch,
    file_id: &str,
    file: &ManifestFile,
    part: &Path,
    body: Body,
) -> Result<(), ApiError> {
    let mut out = tokio::fs::File::create(part).await.map_err(ApiError::io)?;
    let mut stream = body.into_data_stream();
    let mut received: u64 = 0;
    let mut last_report = Instant::now();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| {
            ApiError::bad_request("connection_lost", "The connection dropped before the file finished.")
        })?;
        received += chunk.len() as u64;
        if received > file.size {
            return Err(ApiError::bad_request("too_much_data", "The upload is larger than announced."));
        }
        out.write_all(&chunk).await.map_err(ApiError::io)?;
        if batch.cancelled.load(Ordering::SeqCst) {
            return Err(cancelled());
        }
        if last_report.elapsed() >= PROGRESS_EVERY {
            last_report = Instant::now();
            receiver.emit(Event::FileProgress {
                batch_id: batch.id.clone(),
                file_id: file_id.to_string(),
                name: file.name.clone(),
                received,
                size: file.size,
            });
        }
    }
    out.flush().await.map_err(ApiError::io)?;
    drop(out);

    if received != file.size {
        return Err(ApiError::bad_request("connection_lost", "The connection dropped before the file finished."));
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchSummary {
    folder: String,
    saved: usize,
    skipped: usize,
    failed: usize,
}

async fn finish_batch(
    State(receiver): State<Arc<Receiver>>,
    UrlPath(batch_id): UrlPath<String>,
) -> Result<Json<BatchSummary>, ApiError> {
    let batch = receiver.batch(&batch_id)?;
    let file_count = batch.files.lock().expect("files lock").len();
    let summary = {
        let progress = batch.progress.lock().expect("progress lock");
        let saved = progress.done.values().filter(|(s, _)| *s == FileStatus::Saved).count();
        let skipped = progress.done.values().filter(|(s, _)| *s == FileStatus::Skipped).count();
        BatchSummary { folder: batch.folder.clone(), saved, skipped, failed: file_count.saturating_sub(saved + skipped) }
    };
    receiver.batches.lock().expect("batches lock").remove(&batch_id);
    receiver.emit(Event::BatchFinished {
        batch_id,
        folder: summary.folder.clone(),
        saved: summary.saved,
        skipped: summary.skipped,
        failed: summary.failed,
    });
    Ok(Json(summary))
}

async fn cancel_batch(
    State(receiver): State<Arc<Receiver>>,
    UrlPath(batch_id): UrlPath<String>,
) -> Result<StatusCode, ApiError> {
    let batch = receiver.batch(&batch_id)?;
    batch.cancelled.store(true, Ordering::SeqCst);
    receiver.batches.lock().expect("batches lock").remove(&batch_id);
    receiver.emit(Event::BatchCancelled { batch_id });
    Ok(StatusCode::NO_CONTENT)
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 { format!("{bytes} B") } else { format!("{value:.1} {}", UNITS[unit]) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_bytes_reads_naturally() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1536), "1.5 KB");
        assert_eq!(human_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn device_names_are_cleaned() {
        assert_eq!(clean_device("  "), "Phone");
        assert_eq!(clean_device("Andi's\niPhone"), "Andi'siPhone");
        assert_eq!(clean_device(&"x".repeat(100)).len(), 60);
    }
}
