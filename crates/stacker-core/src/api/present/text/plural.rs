//! Plural-aware counts: "1 photo", "3 frames".

/// Plural-aware counts shared by every screen: "1 photo", "3 frames".
pub struct Plural;

impl Plural {
    /// "1 frame", "3 frames".
    pub(super) fn count(n: usize, one: &str, many: &str) -> String {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}")
        }
    }

    pub fn photos(n: usize) -> String {
        Self::count(n, "photo", "photos")
    }

    pub fn frames(n: usize) -> String {
        Self::count(n, "frame", "frames")
    }

    pub fn groups(n: usize) -> String {
        Self::count(n, "group", "groups")
    }
}
