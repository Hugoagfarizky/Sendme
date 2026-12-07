//! Access control: the long key a phone keeps, and the short code a person
//! can type instead of scanning the QR code.

use rand::Rng;

/// Wrong codes allowed before the code is replaced.
pub const MAX_PAIR_FAILURES: u32 = 5;

/// A new random access key: 128 bits as 32 hex characters.
pub fn new_key() -> String {
    let bytes: [u8; 16] = rand::rng().random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A new 6-digit pairing code, such as `"048213"`.
pub fn new_pair_code() -> String {
    format!("{:06}", rand::rng().random_range(0..1_000_000u32))
}

/// Compare secrets without leaking where they first differ.
pub fn secrets_match(given: &str, expected: &str) -> bool {
    let (a, b) = (given.as_bytes(), expected.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Normalise what a person typed: `"482 913"` and `"482-913"` mean `"482913"`.
pub fn normalise_code(typed: &str) -> String {
    typed.chars().filter(char::is_ascii_digit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_32_hex_chars_and_differ() {
        let (a, b) = (new_key(), new_key());
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn pair_codes_are_six_digits() {
        for _ in 0..100 {
            let code = new_pair_code();
            assert_eq!(code.len(), 6);
            assert!(code.chars().all(|c| c.is_ascii_digit()));
        }
    }

    #[test]
    fn secrets_match_only_when_equal() {
        assert!(secrets_match("abc", "abc"));
        assert!(!secrets_match("abd", "abc"));
        assert!(!secrets_match("ab", "abc"));
        assert!(!secrets_match("", "abc"));
    }

    #[test]
    fn typed_codes_ignore_spaces_and_dashes() {
        assert_eq!(normalise_code(" 482 913 "), "482913");
        assert_eq!(normalise_code("482-913"), "482913");
    }
}
