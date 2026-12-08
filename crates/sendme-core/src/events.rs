//! Events the receiver reports while it works. The desktop app forwards them
//! to the window; tests collect them.

use std::sync::Arc;

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileStatus {
    /// Written to disk.
    Saved,
    /// Already on the laptop (same path and size), not written again.
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum Event {
    #[serde(rename = "device:seen")]
    DeviceSeen { device: String, ip: String },
    /// A phone typed the right pairing code and received the key.
    #[serde(rename = "device:paired")]
    DevicePaired { device: String, ip: String },
    /// The 6-digit code changed (used once, or too many wrong tries).
    #[serde(rename = "pair:code-changed")]
    PairCodeChanged { code: String },
    #[serde(rename = "batch:started")]
    BatchStarted {
        batch_id: String,
        device: String,
        folder: String,
        /// Absolute path of the album folder, for "Open folder".
        dir: String,
        file_count: usize,
        total_bytes: u64,
        /// Files already on the laptop, skipped before any upload.
        skip_count: usize,
        skip_bytes: u64,
    },
    /// The phone added more files to a running batch ("Send more"). Counts are
    /// the added files only; add them to the batch's totals.
    #[serde(rename = "batch:grown")]
    BatchGrown {
        batch_id: String,
        added_files: usize,
        added_bytes: u64,
        skip_count: usize,
        skip_bytes: u64,
    },
    #[serde(rename = "file:progress")]
    FileProgress {
        batch_id: String,
        file_id: String,
        name: String,
        received: u64,
        size: u64,
    },
    #[serde(rename = "file:done")]
    FileDone {
        batch_id: String,
        file_id: String,
        status: FileStatus,
        /// Path relative to the save root, for display.
        path: String,
        size: u64,
    },
    #[serde(rename = "file:failed")]
    FileFailed {
        batch_id: String,
        file_id: String,
        name: String,
        size: u64,
        reason: String,
    },
    #[serde(rename = "batch:finished")]
    BatchFinished {
        batch_id: String,
        folder: String,
        saved: usize,
        skipped: usize,
        failed: usize,
    },
    #[serde(rename = "batch:cancelled")]
    BatchCancelled { batch_id: String },
}

/// Where events go. Must be cheap: it is called from upload loops.
pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// A sink that drops everything.
pub fn discard() -> EventSink {
    Arc::new(|_| {})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_serialise_with_type_tag_and_camel_case_fields() {
        let json = serde_json::to_value(Event::FileDone {
            batch_id: "b1".into(),
            file_id: "f1".into(),
            status: FileStatus::Skipped,
            path: "Bali/a.jpg".into(),
            size: 3,
        })
        .unwrap();
        assert_eq!(json["type"], "file:done");
        assert_eq!(json["batchId"], "b1");
        assert_eq!(json["status"], "skipped");
    }
}
