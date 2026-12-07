mod firewall;
mod history;
mod settings;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use history::{History, HistoryEntry};
use sendme_core::{Event, EventSink, LanAddress, Receiver, ReceiverConfig, RunningServer};
use serde::Serialize;
use settings::{Settings, Theme};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

/// Event channel the window listens on; payloads are `sendme_core::Event`.
const EVENT_CHANNEL: &str = "sendme-event";
/// Fired when the receiver starts, stops, fails or its settings change, so
/// the window refreshes its status.
const STATUS_CHANNEL: &str = "receiver-changed";

struct AppState {
    receiver: Arc<Receiver>,
    server: Mutex<Option<RunningServer>>,
    error: Mutex<Option<String>>,
    settings: Mutex<Settings>,
    settings_file: PathBuf,
    history: Mutex<History>,
}

impl AppState {
    /// Change the settings and write them to disk.
    fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings, String> {
        let mut settings = self.settings.lock().expect("settings lock");
        let mut next = settings.clone();
        change(&mut next);
        next.save(&self.settings_file)
            .map_err(|err| format!("Couldn't save the settings ({err})."))?;
        *settings = next.clone();
        Ok(next)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReceiverStatus {
    running: bool,
    port: Option<u16>,
    addresses: Vec<LanAddress>,
    /// `ip:port` to type on the phone, for the best address.
    address: Option<String>,
    /// Link the QR code opens, with the key in it.
    url: Option<String>,
    qr_svg: Option<String>,
    pair_code: String,
    save_root: PathBuf,
    error: Option<String>,
}

/// The settings the window may show and change. The key stays in Rust.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    save_root: PathBuf,
    theme: Theme,
    port: u16,
}

impl From<&Settings> for SettingsView {
    fn from(settings: &Settings) -> Self {
        Self { save_root: settings.save_root.clone(), theme: settings.theme, port: settings.port }
    }
}

#[tauri::command]
fn app_info() -> sendme_core::AppInfo {
    sendme_core::app_info()
}

#[tauri::command]
fn receiver_status(state: tauri::State<'_, AppState>) -> ReceiverStatus {
    let config = state.receiver.config();
    let port = state.server.lock().expect("server lock").as_ref().map(|s| s.port);
    let addresses = sendme_core::lan_addresses();
    let address = match (addresses.first(), port) {
        (Some(best), Some(port)) => Some(format!("{}:{port}", best.ip)),
        _ => None,
    };
    let url = address.as_ref().map(|a| format!("http://{a}/?k={}", config.key));
    ReceiverStatus {
        running: port.is_some(),
        port,
        qr_svg: url.as_deref().and_then(sendme_core::qr::svg),
        addresses,
        address,
        url,
        pair_code: state.receiver.pair_code(),
        save_root: config.save_root,
        error: state.error.lock().expect("error lock").clone(),
    }
}

#[tauri::command]
fn new_pair_code(state: tauri::State<'_, AppState>) -> String {
    state.receiver.new_pair_code()
}

#[tauri::command]
fn get_settings(state: tauri::State<'_, AppState>) -> SettingsView {
    SettingsView::from(&*state.settings.lock().expect("settings lock"))
}

/// Save new batches under `path`. Batches already running keep their folder.
#[tauri::command]
fn set_save_root(app: AppHandle, state: tauri::State<'_, AppState>, path: String) -> Result<SettingsView, String> {
    let root = PathBuf::from(path.trim());
    if !root.is_absolute() {
        return Err("Choose a full folder path, like D:\\Photos\\Sendme.".into());
    }
    std::fs::create_dir_all(&root).map_err(|err| format!("Couldn't use that folder ({err})."))?;
    let settings = state.update_settings(|s| s.save_root = root.clone())?;
    state.receiver.update_config(|config| config.save_root = root);
    let _ = app.emit(STATUS_CHANNEL, ());
    Ok(SettingsView::from(&settings))
}

#[tauri::command]
fn set_theme(window: WebviewWindow, state: tauri::State<'_, AppState>, theme: Theme) -> Result<SettingsView, String> {
    let settings = state.update_settings(|s| s.theme = theme)?;
    apply_theme(&window, theme);
    Ok(SettingsView::from(&settings))
}

/// Open a folder in Explorer. Only folders: a file path could start a program.
#[tauri::command]
fn open_folder(app: AppHandle, state: tauri::State<'_, AppState>, path: String) -> Result<(), String> {
    let folder = PathBuf::from(&path);
    if folder == state.receiver.config().save_root {
        // The save folder may not exist until the first batch arrives.
        let _ = std::fs::create_dir_all(&folder);
    }
    if !folder.is_dir() {
        return Err("That folder isn't there any more. It may have been moved or deleted.".into());
    }
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|err| format!("Couldn't open the folder ({err})."))
}

#[tauri::command]
fn get_history(state: tauri::State<'_, AppState>) -> Vec<HistoryEntry> {
    state.history.lock().expect("history lock").entries().to_vec()
}

#[tauri::command]
fn clear_history(state: tauri::State<'_, AppState>) -> Result<(), String> {
    state
        .history
        .lock()
        .expect("history lock")
        .clear()
        .map_err(|err| format!("Couldn't clear the list ({err})."))
}

/// Ask Windows (with a UAC prompt) to let phones reach Sendme on private networks.
#[tauri::command]
async fn allow_in_firewall() -> Result<firewall::Outcome, String> {
    tauri::async_runtime::spawn_blocking(firewall::allow_sendme)
        .await
        .map_err(|err| err.to_string())?
}

#[tauri::command]
fn open_wifi_settings(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url("ms-settings:network-wifi", None::<&str>)
        .map_err(|err| format!("Couldn't open Wi-Fi settings ({err})."))
}

/// Keep the history and tell the user when an album has landed.
fn after_event(app: &AppHandle, event: &Event) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let ended = state.history.lock().expect("history lock").observe(event);
    let Some(entry) = ended else { return };

    // The window already shows it; only interrupt when the person is elsewhere.
    let focused = app
        .get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false);
    if focused {
        return;
    }
    let (title, body) = notification_text(&entry);
    let _ = app.notification().builder().title(title).body(body).show();
}

fn notification_text(entry: &HistoryEntry) -> (String, String) {
    let files = |n: usize| if n == 1 { "1 file".to_string() } else { format!("{n} files") };
    if entry.cancelled {
        return (
            "Transfer stopped".into(),
            format!("{} saved to {} before {} cancelled.", files(entry.saved), entry.folder, entry.device),
        );
    }
    let mut body = format!("{} from {} saved to {}.", files(entry.saved), entry.device, entry.folder);
    if entry.skipped > 0 {
        body.push_str(&format!(" {} already there.", entry.skipped));
    }
    if entry.failed > 0 {
        body.push_str(&format!(" {} failed.", entry.failed));
        return ("Album saved with errors".into(), body);
    }
    ("Album saved".into(), body)
}

fn apply_theme(window: &WebviewWindow, theme: Theme) {
    let native = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    let _ = window.set_theme(native);
}

fn start_receiver(app: &AppHandle, port: u16) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        match sendme_core::start(state.receiver.clone(), port).await {
            Ok(server) => {
                *state.server.lock().expect("server lock") = Some(server);
                *state.error.lock().expect("error lock") = None;
            }
            Err(err) => {
                *state.error.lock().expect("error lock") =
                    Some(format!("Couldn't open a port for receiving ({err})."));
            }
        }
        let _ = app.emit(STATUS_CHANNEL, ());
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be registered first: a second launch focuses the running window
        // instead of starting a second server on the same port (PRD F-35).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let pictures = app.path().picture_dir().unwrap_or_else(|_| config_dir.clone());
            let settings_file = config_dir.join("settings.json");
            let settings = Settings::load_or_create(&settings_file, pictures.join("Sendme"));

            if let Some(window) = app.get_webview_window("main") {
                apply_theme(&window, settings.theme);
            }

            let history = History::load(config_dir.join("history.json"));

            let handle = app.handle().clone();
            let sink: EventSink = Arc::new(move |event| {
                let _ = handle.emit(EVENT_CHANNEL, &event);
                after_event(&handle, &event);
            });
            let receiver = Receiver::new(
                ReceiverConfig {
                    key: settings.key.clone(),
                    save_root: settings.save_root.clone(),
                    laptop_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Laptop".into()),
                },
                sink,
            );
            let port = settings.port;
            app.manage(AppState {
                receiver,
                server: Mutex::new(None),
                error: Mutex::new(None),
                settings: Mutex::new(settings),
                settings_file,
                history: Mutex::new(history),
            });
            start_receiver(app.handle(), port);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            receiver_status,
            new_pair_code,
            get_settings,
            set_save_root,
            set_theme,
            open_folder,
            get_history,
            clear_history,
            allow_in_firewall,
            open_wifi_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sendme");
}
