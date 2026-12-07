//! Turning names that come from a phone into safe Windows path components.
//!
//! Every path the receiver writes is built only from components that went
//! through [`component`], so a client can never point outside the save root
//! (PRD F-26).

/// Longest file name we keep, in characters (extension included).
pub const MAX_FILE_NAME: usize = 150;
/// Longest album or folder name we keep, in characters.
pub const MAX_FOLDER_NAME: usize = 80;
/// Deepest subfolder chain kept inside an album.
pub const MAX_DIR_DEPTH: usize = 8;

const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Make one path component safe: no separators, no characters Windows
/// forbids, no reserved device names, no trailing dots or spaces, never
/// empty, `.` or `..`, and at most `max_chars` characters with the extension kept.
pub fn component(raw: &str, max_chars: usize) -> String {
    let replaced: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();

    let trimmed = replaced.trim_start().trim_end_matches(['.', ' ']);
    let mut name = if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "_".to_string()
    } else {
        trimmed.to_string()
    };

    let stem = name.split('.').next().unwrap_or("").trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        name.insert(0, '_');
    }

    truncate_keeping_extension(&name, max_chars.max(1))
}

/// Safe file name.
pub fn file_name(raw: &str) -> String {
    component(raw, MAX_FILE_NAME)
}

/// Safe album / folder name.
pub fn folder_name(raw: &str) -> String {
    component(raw, MAX_FOLDER_NAME)
}

/// Split a phone-supplied subfolder path (`"Trip/Day 1"`) into safe
/// components. `.` and `..` and empty parts are dropped rather than replaced,
/// and the depth is capped.
pub fn dir_components(raw: &str) -> Vec<String> {
    raw.split(['/', '\\'])
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != "." && *part != "..")
        .take(MAX_DIR_DEPTH)
        .map(folder_name)
        .collect()
}

fn truncate_keeping_extension(name: &str, max_chars: usize) -> String {
    if name.chars().count() <= max_chars {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(dot) if dot > 0 && name.len() - dot <= 11 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    };
    let keep = max_chars.saturating_sub(ext.chars().count()).max(1);
    let short: String = stem.chars().take(keep).collect();
    let short = short.trim_end_matches(['.', ' ']);
    let short = if short.is_empty() { "_" } else { short };
    format!("{short}{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_ordinary_names() {
        assert_eq!(file_name("IMG_0001.JPG"), "IMG_0001.JPG");
        assert_eq!(file_name("Liburan Bali – hari 1.mp4"), "Liburan Bali – hari 1.mp4");
        assert_eq!(folder_name("Bali 2026"), "Bali 2026");
    }

    #[test]
    fn strips_separators_and_traversal() {
        // One harmless component: the separators are gone, so ".." is just text.
        assert_eq!(file_name("..\\..\\Windows\\evil.jpg"), ".._.._Windows_evil.jpg");
        assert_eq!(file_name("../../etc/passwd"), ".._.._etc_passwd");
        assert_eq!(file_name(".."), "_");
        assert_eq!(file_name("."), "_");
        assert_eq!(file_name(""), "_");
        assert_eq!(file_name("   "), "_");
    }

    #[test]
    fn replaces_windows_forbidden_characters() {
        assert_eq!(file_name("a<b>c:d\"e|f?g*h.png"), "a_b_c_d_e_f_g_h.png");
        assert_eq!(file_name("tab\there\u{0}.jpg"), "tab_here_.jpg");
    }

    #[test]
    fn trims_trailing_dots_and_spaces() {
        assert_eq!(file_name("photo.jpg. . "), "photo.jpg");
        assert_eq!(folder_name("Album..."), "Album");
    }

    #[test]
    fn escapes_reserved_device_names() {
        assert_eq!(file_name("CON"), "_CON");
        assert_eq!(file_name("nul.txt"), "_nul.txt");
        assert_eq!(file_name("com1.jpg"), "_com1.jpg");
        assert_eq!(file_name("CONSOLE.jpg"), "CONSOLE.jpg");
    }

    #[test]
    fn truncates_but_keeps_extension() {
        let long = format!("{}.heic", "a".repeat(400));
        let safe = file_name(&long);
        assert_eq!(safe.chars().count(), MAX_FILE_NAME);
        assert!(safe.ends_with(".heic"));
    }

    #[test]
    fn dir_components_drop_traversal_and_cap_depth() {
        assert_eq!(dir_components("Trip/Day 1"), vec!["Trip", "Day 1"]);
        assert_eq!(dir_components("../..//./a\\b"), vec!["a", "b"]);
        assert_eq!(dir_components(""), Vec::<String>::new());
        let deep = (0..20).map(|i| i.to_string()).collect::<Vec<_>>().join("/");
        assert_eq!(dir_components(&deep).len(), MAX_DIR_DEPTH);
    }
}
