//! Sendme core: everything the LAN receiver does that does not need a window.
//! The HTTP server, storage, duplicate handling, path sanitising and LAN
//! address discovery live here; the Tauri app only starts it and shows events.

pub mod auth;
pub mod events;
pub mod net;
pub mod qr;
pub mod sanitize;
pub mod server;
pub mod storage;

pub use events::{Event, EventSink, FileStatus};
pub use net::{lan_addresses, LanAddress};
pub use server::{router, start, ReceiverConfig, Receiver, RunningServer};

use serde::Serialize;

/// Product name shown in the UI and sent to phones.
pub const APP_NAME: &str = "Sendme";

/// Port the LAN server tries first. If it is taken, the next ports up to
/// `DEFAULT_PORT + PORT_FALLBACK_RANGE` are tried (PRD F-01).
pub const DEFAULT_PORT: u16 = 47820;
pub const PORT_FALLBACK_RANGE: u16 = 10;

/// Basic facts about this build, shown in the desktop UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub default_port: u16,
}

pub fn app_info() -> AppInfo {
    AppInfo {
        name: APP_NAME,
        version: env!("CARGO_PKG_VERSION"),
        default_port: DEFAULT_PORT,
    }
}

/// Ports to try, in order, when starting the server.
pub fn candidate_ports(start: u16) -> impl Iterator<Item = u16> {
    (0..=PORT_FALLBACK_RANGE).filter_map(move |offset| start.checked_add(offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_reports_name_version_and_port() {
        let info = app_info();
        assert_eq!(info.name, "Sendme");
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert_eq!(info.default_port, 47820);
    }

    #[test]
    fn app_info_serialises_camel_case_for_the_ui() {
        let json = serde_json::to_value(app_info()).unwrap();
        assert_eq!(json["defaultPort"], 47820);
    }

    #[test]
    fn candidate_ports_cover_the_fallback_range() {
        let ports: Vec<u16> = candidate_ports(DEFAULT_PORT).collect();
        assert_eq!(ports.first(), Some(&47820));
        assert_eq!(ports.last(), Some(&47830));
        assert_eq!(ports.len(), 11);
    }

    #[test]
    fn candidate_ports_stop_at_the_top_of_the_port_range() {
        let ports: Vec<u16> = candidate_ports(u16::MAX - 2).collect();
        assert_eq!(ports, vec![u16::MAX - 2, u16::MAX - 1, u16::MAX]);
    }
}
