//! Plural-aware counts: "1 photo", "3 frames".

/// "1 frame", "3 frames".
pub(super) fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

pub fn photos(n: usize) -> String {
    count(n, "photo", "photos")
}

pub fn frames(n: usize) -> String {
    count(n, "frame", "frames")
}

pub(super) fn groups(n: usize) -> String {
    count(n, "group", "groups")
}
