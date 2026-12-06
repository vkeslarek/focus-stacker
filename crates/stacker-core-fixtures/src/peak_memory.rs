//! The memory the running process has used, read from `/proc`.

/// The resident memory of the running test process (Linux).
pub struct PeakMemory;

impl PeakMemory {
    /// Peak resident set of this process in kB (`VmHWM`).
    pub fn peak_kb() -> u64 {
        Self::field_kb("VmHWM:").expect("VmHWM in /proc/self/status")
    }

    /// Restarts the peak counter, so an earlier test of this binary does not count.
    pub fn reset_peak() {
        std::fs::write("/proc/self/clear_refs", "5").expect("reset VmHWM");
    }

    /// `(RssAnon, RssFile)` of this process in kB.
    pub fn resident_split_kb() -> (u64, u64) {
        (
            Self::field_kb("RssAnon:").unwrap_or(0),
            Self::field_kb("RssFile:").unwrap_or(0),
        )
    }

    /// The value in kB of the `/proc/self/status` field called `name` (with its colon).
    fn field_kb(name: &str) -> Option<u64> {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|value| value.trim().trim_end_matches("kB").trim().parse().ok())
    }
}
