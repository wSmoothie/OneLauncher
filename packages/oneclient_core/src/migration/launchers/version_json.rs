//! Tells a game version from any other name

/// `1.8.9`, `1.21`, `26.1`, `24w14a`, `1.21-pre1`, `26.1-snapshot-1`
pub(super) fn looks_like_game_version(text: &str) -> bool {
    let release = |s: &str| {
        let parts: Vec<&str> = s.split('.').collect();
        (2..=3).contains(&parts.len())
            && parts
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
            && parts[0] != "0"
    };
    let snapshot = |s: &str| {
        let b = s.as_bytes();
        b.len() == 6
            && b[..2].iter().all(u8::is_ascii_digit)
            && b[2] == b'w'
            && b[3..5].iter().all(u8::is_ascii_digit)
            && b[5].is_ascii_lowercase()
    };
    let base = text
        .split_once("-pre")
        .or_else(|| text.split_once("-rc"))
        .or_else(|| text.split_once("-snapshot"))
        .map_or(text, |(base, _)| base);
    release(base) || snapshot(text)
}
