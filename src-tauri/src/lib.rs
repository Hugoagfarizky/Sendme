mod settings;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sendme_core::{EventSink, LanAddress, Receiver, ReceiverConfig, RunningServer};
use serde::Serialize;
use settings::Settings;
use tauri::{AppHandle, Emitter, Manager};

/// Event channel the window listens on; payloads are `sendme_core::Event`.
const EVENT_CHANNEL: &str = "sendme-event";
/// Fired when the receiver starts, stops or fails, so the window refreshes its status.
const STATUS_CHANNEL: &str = "receiver-changed";

struct AppState {
    receiver: Arc<Receiver>,
    server: Mutex<Option<RunningServer>>,
    error: Mutex<Option<String>>,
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

fn start_receiver(app: &AppHandle, settings: &Settings) {
    let app = app.clone();
    let port = settings.port;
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
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let pictures = app.path().picture_dir().unwrap_or_else(|_| config_dir.clone());
            let settings = Settings::load_or_create(&config_dir.join("settings.json"), pictures.join("Sendme"));

            let handle = app.handle().clone();
            let sink: EventSink = Arc::new(move |event| {
                let _ = handle.emit(EVENT_CHANNEL, &event);
            });
            let receiver = Receiver::new(
                ReceiverConfig {
                    key: settings.key.clone(),
                    save_root: settings.save_root.clone(),
                    laptop_name: std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Laptop".into()),
                },
                sink,
            );
            app.manage(AppState { receiver, server: Mutex::new(None), error: Mutex::new(None) });
            start_receiver(app.handle(), &settings);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![app_info, receiver_status, new_pair_code])
        .run(tauri::generate_context!())
        .expect("error while running Sendme");
}
