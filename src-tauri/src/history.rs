//! The last albums received, kept in `history.json` next to the settings
//! (PRD F-33), so the Transfers list survives a restart.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sendme_core::{Event, FileStatus};
use serde::{Deserialize, Serialize};

pub const MAX_ENTRIES: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub device: String,
    pub folder: String,
    pub dir: String,
    pub file_count: usize,
    pub total_bytes: u64,
    pub saved: usize,
    pub skipped: usize,
    pub failed: usize,
    pub cancelled: bool,
    /// Milliseconds since 1970.
    pub finished_at: u64,
}

/// What a running batch has done so far, for the entry written when it ends.
#[derive(Debug, Default)]
struct Running {
    device: String,
    folder: String,
    dir: String,
    file_count: usize,
    total_bytes: u64,
    saved: usize,
    skipped: usize,
    failed: HashSet<String>,
}

pub struct History {
    file: PathBuf,
    entries: Vec<HistoryEntry>,
    running: HashMap<String, Running>,
}

impl History {
    pub fn load(file: PathBuf) -> Self {
        let entries = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Vec<HistoryEntry>>(&bytes).ok())
            .unwrap_or_default();
        Self { file, entries, running: HashMap::new() }
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn clear(&mut self) -> std::io::Result<()> {
        self.entries.clear();
        save(&self.file, &self.entries)
    }

    /// Follow one receiver event. Returns the entry when a batch has just
    /// ended (finished or cancelled), after writing it to disk.
    pub fn observe(&mut self, event: &Event) -> Option<HistoryEntry> {
        match event {
            Event::BatchStarted { batch_id, device, folder, dir, file_count, total_bytes, skip_count, .. } => {
                self.running.insert(
                    batch_id.clone(),
                    Running {
                        device: device.clone(),
                        folder: folder.clone(),
                        dir: dir.clone(),
                        file_count: *file_count,
                        total_bytes: *total_bytes,
                        skipped: *skip_count,
                        ..Running::default()
                    },
                );
                None
            }
            Event::BatchGrown { batch_id, added_files, added_bytes, skip_count, .. } => {
                if let Some(run) = self.running.get_mut(batch_id) {
                    run.file_count += added_files;
                    run.total_bytes += added_bytes;
                    run.skipped += skip_count;
                }
                None
            }
            Event::FileDone { batch_id, file_id, status, .. } => {
                if let Some(run) = self.running.get_mut(batch_id) {
                    run.failed.remove(file_id);
                    match status {
                        FileStatus::Saved => run.saved += 1,
                        FileStatus::Skipped => run.skipped += 1,
                    }
                }
                None
            }
            Event::FileFailed { batch_id, file_id, .. } => {
                if let Some(run) = self.running.get_mut(batch_id) {
                    run.failed.insert(file_id.clone());
                }
                None
            }
            Event::BatchFinished { batch_id, saved, skipped, failed, .. } => {
                let run = self.running.remove(batch_id)?;
                Some(self.record(batch_id, run, (*saved, *skipped, *failed), false))
            }
            Event::BatchCancelled { batch_id } => {
                let run = self.running.remove(batch_id)?;
                let counts = (run.saved, run.skipped, run.failed.len());
                Some(self.record(batch_id, run, counts, true))
            }
            _ => None,
        }
    }

    fn record(&mut self, id: &str, run: Running, counts: (usize, usize, usize), cancelled: bool) -> HistoryEntry {
        let entry = HistoryEntry {
            id: id.to_string(),
            device: run.device,
            folder: run.folder,
            dir: run.dir,
            file_count: run.file_count,
            total_bytes: run.total_bytes,
            saved: counts.0,
            skipped: counts.1,
            failed: counts.2,
            cancelled,
            finished_at: now_ms(),
        };
        self.entries.retain(|e| e.id != entry.id);
        self.entries.insert(0, entry.clone());
        self.entries.truncate(MAX_ENTRIES);
        // History is a convenience: a failed write must not break receiving.
        let _ = save(&self.file, &self.entries);
        entry
    }
}

fn save(file: &Path, entries: &[HistoryEntry]) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_vec_pretty(entries).map_err(std::io::Error::other)?;
    std::fs::write(file, json)
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(id: &str) -> Event {
        Event::BatchStarted {
            batch_id: id.into(),
            device: "Samsung".into(),
            folder: "Bali".into(),
            dir: "D:/x/Bali".into(),
            file_count: 3,
            total_bytes: 30,
            skip_count: 1,
            skip_bytes: 10,
        }
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sendme-history-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("history.json")
    }

    #[test]
    fn finished_batches_are_saved_and_reloaded_newest_first() {
        let file = temp_file("finish");
        let mut history = History::load(file.clone());
        history.observe(&started("a"));
        history.observe(&Event::BatchFinished {
            batch_id: "a".into(),
            folder: "Bali".into(),
            saved: 2,
            skipped: 1,
            failed: 0,
        });
        history.observe(&started("b"));
        history.observe(&Event::BatchFinished {
            batch_id: "b".into(),
            folder: "Bali".into(),
            saved: 0,
            skipped: 3,
            failed: 0,
        });

        let reloaded = History::load(file.clone());
        let ids: Vec<_> = reloaded.entries().iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["b", "a"]);
        assert_eq!(reloaded.entries()[1].saved, 2);
        assert_eq!(reloaded.entries()[1].device, "Samsung");
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn cancelled_batches_count_what_happened_and_retries_clear_failures() {
        let file = temp_file("cancel");
        let mut history = History::load(file.clone());
        history.observe(&started("c"));
        history.observe(&Event::FileFailed {
            batch_id: "c".into(),
            file_id: "f1".into(),
            name: "a.jpg".into(),
            size: 10,
            reason: "dropped".into(),
        });
        history.observe(&Event::FileDone {
            batch_id: "c".into(),
            file_id: "f1".into(),
            status: FileStatus::Saved,
            path: "Bali/a.jpg".into(),
            size: 10,
        });
        let entry = history.observe(&Event::BatchCancelled { batch_id: "c".into() }).unwrap();
        assert!(entry.cancelled);
        assert_eq!((entry.saved, entry.skipped, entry.failed), (1, 1, 0));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn only_the_last_fifty_are_kept() {
        let file = temp_file("cap");
        let mut history = History::load(file.clone());
        for i in 0..(MAX_ENTRIES + 5) {
            let id = format!("b{i}");
            history.observe(&started(&id));
            history.observe(&Event::BatchCancelled { batch_id: id });
        }
        assert_eq!(history.entries().len(), MAX_ENTRIES);
        assert_eq!(history.entries()[0].id, format!("b{}", MAX_ENTRIES + 4));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
