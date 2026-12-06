//! Plural-aware counts: "1 photo", "3 frames".

/// Plural-aware counts shared by every screen: "1 photo", "3 frames".
pub struct Plural;

impl Plural {
    /// "1 frame", "3 frames".
    pub(super) fn count(amount: usize, one: &str, many: &str) -> String {
        if amount == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {many}", n = amount)
        }
    }

    pub fn photos(count: usize) -> String {
        Self::count(count, "photo", "photos")
    }

    pub fn frames(count: usize) -> String {
        Self::count(count, "frame", "frames")
    }

    pub fn groups(count: usize) -> String {
        Self::count(count, "group", "groups")
    }
}
