//! Where the frame cache lives on disk and the cleaning of what a killed run left behind.

use crate::{Error, Result};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Directories older than this are leftovers of a run that was killed.
pub(super) const STALE_AFTER: Duration = Duration::from_secs(24 * 3600);

/// Where the frame caches of a run live on disk.
pub struct CacheLocation;

impl CacheLocation {
    /// `$XDG_CACHE_HOME/focus-stacker`, else `~/.cache/focus-stacker`; on Windows
    /// `%LOCALAPPDATA%\focus-stacker\cache`.
    pub fn base() -> Result<PathBuf> {
        let get = |key: &str| std::env::var(key).ok();
        crate::platform::Os::current().cache_base(&get)
    }

    /// [`CacheLocation::base`] for given values of the two environment variables.
    pub fn base_from(xdg_cache_home: Option<&str>, home: Option<&str>) -> Result<PathBuf> {
        match (xdg_cache_home.filter(|value| !value.is_empty()), home) {
            (Some(xdg), _) => Ok(Path::new(xdg).join("focus-stacker")),
            (None, Some(home)) if !home.is_empty() => {
                Ok(Path::new(home).join(".cache").join("focus-stacker"))
            }
            _ => Err(Error::Invalid(
                "no cache directory: neither XDG_CACHE_HOME nor HOME is set".into(),
            )),
        }
    }

    /// Removes the run directories of `base` last modified more than `maximum_age` ago.
    pub fn clean_stale(base: &Path, maximum_age: Duration) {
        let Ok(entries) = std::fs::read_dir(base) else {
            return;
        };
        let now = SystemTime::now();
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| {
                    now.duration_since(modified)
                        .is_ok_and(|age| age > maximum_age)
                });
            if old {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cache base is under `XDG_CACHE_HOME`, else under the home folder, and an empty value
    /// counts as unset.
    #[test]
    fn cache_base_follows_xdg_then_home() {
        assert_eq!(
            CacheLocation::base_from(Some("/x/cache"), Some("/home/u")).unwrap(),
            PathBuf::from("/x/cache/focus-stacker")
        );
        assert_eq!(
            CacheLocation::base_from(None, Some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.cache/focus-stacker")
        );
        assert_eq!(
            CacheLocation::base_from(Some(""), Some("/home/u")).unwrap(),
            PathBuf::from("/home/u/.cache/focus-stacker")
        );
        assert!(CacheLocation::base_from(None, None).is_err());
    }
}
