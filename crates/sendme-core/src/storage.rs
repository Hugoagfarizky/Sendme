//! Where received files go on disk, and how duplicates are recognised.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;

use crate::sanitize;

/// Folder a batch is saved into, directly under the save root (PRD F-21).
/// With an album: the album's name. Without: `<device> <YYYY-MM-DD>`.
pub fn batch_folder_name(album: Option<&str>, device: &str, date: NaiveDate) -> String {
    match album.map(str::trim).filter(|a| !a.is_empty()) {
        Some(album) => sanitize::folder_name(album),
        None => {
            let device = device.trim();
            let device = if device.is_empty() { "Phone" } else { device };
            sanitize::folder_name(&format!("{device} {}", date.format("%Y-%m-%d")))
        }
    }
}

/// Final path of a file: `<batch folder>/<subfolders…>/<name>`, all parts
/// already sanitised.
pub fn target_path(batch_dir: &Path, dirs: &[String], name: &str) -> PathBuf {
    let mut path = batch_dir.to_path_buf();
    path.extend(dirs);
    path.push(name);
    path
}

/// What is already at a target path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    Missing,
    /// A file of the same size: treated as the same file and skipped (F-24).
    SameSize,
    /// Something else is there: the new file gets a numbered name.
    Different,
}

pub fn check_existing(path: &Path, size: u64) -> Existing {
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() == size => Existing::SameSize,
        Ok(_) => Existing::Different,
        Err(_) => Existing::Missing,
    }
}

/// First free variant of `path`: `name.ext`, then `name (1).ext`,
/// `name (2).ext`, … A path is taken if it exists on disk or `reserved` says so
/// (another upload is about to claim it).
pub fn free_path(path: &Path, reserved: impl Fn(&Path) -> bool) -> PathBuf {
    let is_free = |p: &Path| !p.exists() && !reserved(p);
    if is_free(path) {
        return path.to_path_buf();
    }
    let parent = path.parent().unwrap_or(Path::new(""));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|e| e.to_str());
    (1u32..)
        .map(|n| match ext {
            Some(ext) => parent.join(format!("{stem} ({n}).{ext}")),
            None => parent.join(format!("{stem} ({n})")),
        })
        .find(|candidate| is_free(candidate))
        .expect("an unbounded range always yields a free name")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use std::fs;

    fn date() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 8).unwrap()
    }

    #[test]
    fn album_name_becomes_the_folder() {
        assert_eq!(batch_folder_name(Some("Bali 2026"), "iPhone", date()), "Bali 2026");
        assert_eq!(batch_folder_name(Some("  ../Bali  "), "iPhone", date()), ".._Bali");
    }

    #[test]
    fn no_album_uses_device_and_date() {
        assert_eq!(batch_folder_name(None, "Andi's iPhone", date()), "Andi's iPhone 2026-12-08");
        assert_eq!(batch_folder_name(Some("   "), "", date()), "Phone 2026-12-08");
    }

    #[test]
    fn target_path_joins_dirs_and_name() {
        let path = target_path(Path::new("root/Bali"), &["Day 1".into()], "a.jpg");
        assert_eq!(path, Path::new("root/Bali/Day 1/a.jpg"));
    }

    #[test]
    fn existing_file_is_compared_by_size() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jpg");
        assert_eq!(check_existing(&file, 3), Existing::Missing);
        fs::write(&file, b"abc").unwrap();
        assert_eq!(check_existing(&file, 3), Existing::SameSize);
        assert_eq!(check_existing(&file, 4), Existing::Different);
        assert_eq!(check_existing(dir.path(), 0), Existing::Different);
    }

    #[test]
    fn free_path_numbers_collisions_and_respects_reservations() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jpg");
        assert_eq!(free_path(&file, |_| false), file);

        fs::write(&file, b"x").unwrap();
        assert_eq!(free_path(&file, |_| false), dir.path().join("a (1).jpg"));

        let reserved: HashSet<PathBuf> = [dir.path().join("a (1).jpg")].into();
        assert_eq!(free_path(&file, |p| reserved.contains(p)), dir.path().join("a (2).jpg"));

        let bare = dir.path().join("README");
        fs::write(&bare, b"x").unwrap();
        assert_eq!(free_path(&bare, |_| false), dir.path().join("README (1)"));
    }
}
