//! End-to-end tests: requests go through the real router and land on disk.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use bytes::Bytes;
use http_body_util::BodyExt;
use sendme_core::{router, Event, EventSink, Receiver, ReceiverConfig};
use serde_json::{json, Value};
use tower::ServiceExt;

const KEY: &str = "0123456789abcdef0123456789abcdef";

struct Harness {
    app: Router,
    receiver: Arc<Receiver>,
    root: tempfile::TempDir,
    events: Arc<Mutex<Vec<Event>>>,
}

impl Harness {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = events.clone();
        let sink: EventSink = Arc::new(move |e| sink_events.lock().unwrap().push(e));
        let receiver = Receiver::new(
            ReceiverConfig {
                key: KEY.into(),
                save_root: root.path().join("Sendme"),
                laptop_name: "Test laptop".into(),
            },
            sink,
        );
        Self { app: router(receiver.clone()), receiver, root, events }
    }

    fn save_root(&self) -> PathBuf {
        self.root.path().join("Sendme")
    }

    async fn send(&self, request: Request<Body>) -> (StatusCode, Value) {
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() };
        (status, value)
    }

    async fn post_json(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::post(uri)
            .header("x-sendme-key", KEY)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        self.send(request).await
    }

    async fn upload(&self, batch: &str, file: &str, data: &[u8]) -> (StatusCode, Value) {
        let request = Request::put(format!("/api/batches/{batch}/files/{file}"))
            .header("x-sendme-key", KEY)
            .header("content-length", data.len())
            .body(Body::from(data.to_vec()))
            .unwrap();
        self.send(request).await
    }

    fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }
}

fn manifest(album: Option<&str>, files: &[(&str, &str, Option<&str>, usize)]) -> Value {
    json!({
        "device": "Test iPhone",
        "album": album,
        "files": files.iter().map(|(id, name, dir, size)| json!({
            "id": id, "name": name, "dir": dir, "size": size, "lastModified": 1_700_000_000_000i64,
        })).collect::<Vec<_>>(),
    })
}

fn read(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap_or_else(|e| panic!("{} should exist: {e}", path.display()))
}

fn part_files(dir: &Path) -> Vec<PathBuf> {
    walk(dir).into_iter().filter(|p| p.to_string_lossy().ends_with(".sendme-part")).collect()
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                out.extend(walk(&path));
            } else {
                out.push(path);
            }
        }
    }
    out
}

#[tokio::test]
async fn api_requires_the_key() {
    let h = Harness::new();
    let (status, body) = h.send(Request::get("/api/hello").body(Body::empty()).unwrap()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "bad_key");

    let wrong = Request::get("/api/hello").header("x-sendme-key", "nope").body(Body::empty()).unwrap();
    assert_eq!(h.send(wrong).await.0, StatusCode::UNAUTHORIZED);

    let right = Request::get("/api/hello")
        .header("x-sendme-key", KEY)
        .header("x-sendme-device", "Andi%27s%20iPhone")
        .body(Body::empty())
        .unwrap();
    let (status, body) = h.send(right).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["laptopName"], "Test laptop");
    assert!(h.events().iter().any(|e| matches!(e, Event::DeviceSeen { device, .. } if device == "Andi's iPhone")));
}

#[tokio::test]
async fn phone_page_is_public() {
    let h = Harness::new();
    let response = h.app.clone().oneshot(Request::get("/").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response.headers()["content-type"].to_str().unwrap();
    assert!(content_type.starts_with("text/html"), "{content_type}");

    let missing = h.app.clone().oneshot(Request::get("/nope.js").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(missing.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn album_is_saved_into_its_folder_with_dates() {
    let h = Harness::new();
    let (status, batch) = h
        .post_json(
            "/api/batches",
            manifest(Some("Bali 2026"), &[("1", "IMG_0001.JPG", None, 5), ("2", "clip.mov", Some("Day 1"), 3)]),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{batch}");
    assert_eq!(batch["folder"], "Bali 2026");
    assert_eq!(batch["skip"], json!([]));
    let id = batch["batchId"].as_str().unwrap();

    let (status, body) = h.upload(id, "1", b"hello").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body, json!({ "status": "saved", "path": "Bali 2026/IMG_0001.JPG" }));
    let (_, body) = h.upload(id, "2", b"abc").await;
    assert_eq!(body["path"], "Bali 2026/Day 1/clip.mov");

    let photo = h.save_root().join("Bali 2026").join("IMG_0001.JPG");
    assert_eq!(read(&photo), b"hello");
    assert_eq!(read(&h.save_root().join("Bali 2026/Day 1/clip.mov")), b"abc");
    let modified = std::fs::metadata(&photo).unwrap().modified().unwrap();
    assert_eq!(modified, UNIX_EPOCH + Duration::from_millis(1_700_000_000_000));

    let (status, summary) = h.post_json(&format!("/api/batches/{id}/finish"), json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary, json!({ "folder": "Bali 2026", "saved": 2, "skipped": 0, "failed": 0 }));
    assert!(part_files(&h.save_root()).is_empty());
    assert!(h.events().iter().any(|e| matches!(e, Event::BatchFinished { saved: 2, .. })));
}

#[tokio::test]
async fn resending_skips_files_already_on_the_laptop() {
    let h = Harness::new();
    let files = [("1", "a.jpg", None, 3), ("2", "b.jpg", None, 3)];
    let (_, batch) = h.post_json("/api/batches", manifest(Some("Trip"), &files)).await;
    let id = batch["batchId"].as_str().unwrap();
    h.upload(id, "1", b"aaa").await;
    h.post_json(&format!("/api/batches/{id}/finish"), json!({})).await;

    let (_, again) = h.post_json("/api/batches", manifest(Some("Trip"), &files)).await;
    assert_eq!(again["skip"], json!(["1"]));
    let id = again["batchId"].as_str().unwrap();
    // A phone that uploads a skipped file anyway gets "skipped" back.
    let (_, body) = h.upload(id, "1", b"aaa").await;
    assert_eq!(body["status"], "skipped");
    h.upload(id, "2", b"bbb").await;
    let (_, summary) = h.post_json(&format!("/api/batches/{id}/finish"), json!({})).await;
    assert_eq!(summary, json!({ "folder": "Trip", "saved": 1, "skipped": 1, "failed": 0 }));
    assert_eq!(walk(&h.save_root().join("Trip")).len(), 2);
}

#[tokio::test]
async fn different_file_with_same_name_gets_a_number() {
    let h = Harness::new();
    std::fs::create_dir_all(h.save_root().join("Trip")).unwrap();
    std::fs::write(h.save_root().join("Trip/a.jpg"), b"old!").unwrap();

    let (_, batch) = h.post_json("/api/batches", manifest(Some("Trip"), &[("1", "a.jpg", None, 3)])).await;
    let (_, body) = h.upload(batch["batchId"].as_str().unwrap(), "1", b"new").await;
    assert_eq!(body["path"], "Trip/a (1).jpg");
    assert_eq!(read(&h.save_root().join("Trip/a.jpg")), b"old!");
    assert_eq!(read(&h.save_root().join("Trip/a (1).jpg")), b"new");
}

#[tokio::test]
async fn hostile_names_stay_inside_the_save_root() {
    let h = Harness::new();
    let (status, batch) = h
        .post_json(
            "/api/batches",
            manifest(Some("../../outside"), &[("1", "..\\..\\Windows\\evil.jpg", Some("../../x/./y"), 1)]),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, body) = h.upload(batch["batchId"].as_str().unwrap(), "1", b"!").await;
    let saved = h.save_root().join(body["path"].as_str().unwrap());
    assert!(saved.starts_with(h.save_root()));
    assert_eq!(read(&saved), b"!");
    assert_eq!(walk(h.root.path()).len(), 1, "nothing written outside the save root");
}

#[tokio::test]
async fn wrong_length_is_rejected_without_leftovers() {
    let h = Harness::new();
    let (_, batch) = h.post_json("/api/batches", manifest(None, &[("1", "a.jpg", None, 10)])).await;
    let id = batch["batchId"].as_str().unwrap();
    let (status, body) = h.upload(id, "1", b"short").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "size_mismatch");

    let missing_length = Request::put(format!("/api/batches/{id}/files/1"))
        .header("x-sendme-key", KEY)
        .body(Body::from_stream(futures_util::stream::iter(vec![Ok::<_, std::io::Error>(Bytes::from_static(b"x"))])))
        .unwrap();
    assert_eq!(h.send(missing_length).await.0, StatusCode::LENGTH_REQUIRED);
    assert!(part_files(&h.save_root()).is_empty());
}

#[tokio::test]
async fn dropped_connection_leaves_no_file_and_can_be_retried() {
    let h = Harness::new();
    let (_, batch) = h.post_json("/api/batches", manifest(Some("Trip"), &[("1", "big.mp4", None, 8)])).await;
    let id = batch["batchId"].as_str().unwrap();

    let chunks: Vec<Result<Bytes, std::io::Error>> = vec![
        Ok(Bytes::from_static(b"1234")),
        Err(std::io::Error::new(std::io::ErrorKind::ConnectionReset, "wifi gone")),
    ];
    let request = Request::put(format!("/api/batches/{id}/files/1"))
        .header("x-sendme-key", KEY)
        .header("content-length", 8)
        .body(Body::from_stream(futures_util::stream::iter(chunks)))
        .unwrap();
    let (status, body) = h.send(request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "connection_lost");
    assert!(walk(&h.save_root()).is_empty(), "no partial or final file left");
    assert!(h.events().iter().any(|e| matches!(e, Event::FileFailed { .. })));

    let (status, body) = h.upload(id, "1", b"12345678").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "saved");
}

#[tokio::test]
async fn large_upload_streams_in_chunks() {
    let h = Harness::new();
    const CHUNK: usize = 64 * 1024;
    const CHUNKS: usize = 1024; // 64 MiB
    let size = CHUNK * CHUNKS;
    let (_, batch) = h.post_json("/api/batches", manifest(None, &[("v", "video.mp4", None, size)])).await;
    let id = batch["batchId"].as_str().unwrap();

    let stream = futures_util::stream::iter((0..CHUNKS).map(|i| Ok::<_, std::io::Error>(Bytes::from(vec![(i % 251) as u8; CHUNK]))));
    let request = Request::put(format!("/api/batches/{id}/files/v"))
        .header("x-sendme-key", KEY)
        .header("content-length", size)
        .body(Body::from_stream(stream))
        .unwrap();
    let (status, body) = h.send(request).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let saved = h.save_root().join(body["path"].as_str().unwrap());
    assert_eq!(std::fs::metadata(&saved).unwrap().len(), size as u64);
    assert!(body["path"].as_str().unwrap().starts_with("Test iPhone "));
}

#[tokio::test]
async fn cancelled_batch_refuses_more_uploads() {
    let h = Harness::new();
    let (_, batch) = h.post_json("/api/batches", manifest(None, &[("1", "a.jpg", None, 1)])).await;
    let id = batch["batchId"].as_str().unwrap();
    let request = Request::delete(format!("/api/batches/{id}")).header("x-sendme-key", KEY).body(Body::empty()).unwrap();
    assert_eq!(h.send(request).await.0, StatusCode::NO_CONTENT);
    assert_eq!(h.upload(id, "1", b"x").await.0, StatusCode::NOT_FOUND);
    assert!(h.events().iter().any(|e| matches!(e, Event::BatchCancelled { .. })));
}

#[tokio::test]
async fn manifest_is_validated() {
    let h = Harness::new();
    let (status, body) = h.post_json("/api/batches", manifest(None, &[])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "no_files");

    let (status, body) = h.post_json("/api/batches", manifest(None, &[("1", "a", None, 1), ("1", "b", None, 1)])).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "duplicate_file_id");

    let broken = Request::post("/api/batches")
        .header("x-sendme-key", KEY)
        .header("content-type", "application/json")
        .body(Body::from("{not json"))
        .unwrap();
    let (status, body) = h.send(broken).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "bad_manifest");

    let huge = manifest(None, &[("1", "a.mp4", None, usize::MAX / 2)]);
    let (status, body) = h.post_json("/api/batches", huge).await;
    assert_eq!(status, StatusCode::INSUFFICIENT_STORAGE);
    assert_eq!(body["error"], "not_enough_space");
}

#[tokio::test]
async fn pairing_code_hands_out_the_key_once() {
    let h = Harness::new();
    let code = h.receiver.pair_code();
    let pair = |code: String| Request::post("/api/pair")
        .header("content-type", "application/json")
        .body(Body::from(json!({ "code": code, "device": "Android phone" }).to_string()))
        .unwrap();

    let typed = format!("{} {}", &code[..3], &code[3..]);
    let (status, body) = h.send(pair(typed)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["key"], KEY);
    assert!(h.events().iter().any(|e| matches!(e, Event::DevicePaired { device, .. } if device == "Android phone")));

    // Used once: the same code no longer works, and a new one is shown.
    assert_ne!(h.receiver.pair_code(), code);
    assert_eq!(h.send(pair(code)).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn five_wrong_codes_replace_the_code() {
    let h = Harness::new();
    let code = h.receiver.pair_code();
    let wrong = if code == "000000" { "111111" } else { "000000" };
    for _ in 0..5 {
        let request = Request::post("/api/pair")
            .header("content-type", "application/json")
            .body(Body::from(json!({ "code": wrong }).to_string()))
            .unwrap();
        assert_eq!(h.send(request).await.0, StatusCode::FORBIDDEN);
    }
    assert_ne!(h.receiver.pair_code(), code);
    assert!(h.events().iter().any(|e| matches!(e, Event::PairCodeChanged { .. })));
}

#[tokio::test]
async fn send_more_adds_files_to_a_running_batch() {
    let h = Harness::new();
    let (_, batch) = h.post_json("/api/batches", manifest(Some("Trip"), &[("f0", "a.jpg", None, 3)])).await;
    let id = batch["batchId"].as_str().unwrap();
    h.upload(id, "f0", b"aaa").await;

    // An old copy of c.jpg is already on the laptop, so it is skipped straight away.
    std::fs::write(h.save_root().join("Trip").join("c.jpg"), b"ccc").unwrap();
    let more = json!({ "files": manifest(None, &[("f1", "b.jpg", None, 2), ("f2", "c.jpg", None, 3)])["files"] });
    let (status, added) = h.post_json(&format!("/api/batches/{id}/files"), more.clone()).await;
    assert_eq!(status, StatusCode::OK, "{added}");
    assert_eq!(added["skip"], json!(["f2"]));
    assert!(h.events().iter().any(|e| matches!(
        e,
        Event::BatchGrown { added_files: 2, added_bytes: 5, skip_count: 1, skip_bytes: 3, .. }
    )));

    // The same ids again are refused, and nothing is overwritten.
    let (status, body) = h.post_json(&format!("/api/batches/{id}/files"), more).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "duplicate_file_id");

    let (status, body) = h.upload(id, "f1", b"bb").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["path"], "Trip/b.jpg");
    let (_, summary) = h.post_json(&format!("/api/batches/{id}/finish"), json!({})).await;
    assert_eq!(summary, json!({ "folder": "Trip", "saved": 2, "skipped": 1, "failed": 0 }));

    // A finished batch can't grow; the phone starts a new one instead.
    let late = json!({ "files": manifest(None, &[("f3", "d.jpg", None, 1)])["files"] });
    let (status, body) = h.post_json(&format!("/api/batches/{id}/files"), late).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"], "batch_not_found");
}
