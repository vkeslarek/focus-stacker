//! Operating-system rules as pure functions of the OS and the environment, so
//! the Windows rules are tested on Linux.

use crate::error::{Error, Result};
use crate::io::cache::CacheLocation;
use std::path::{Path, PathBuf};

/// The operating systems the application packages for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux.
    Linux,
    /// Windows.
    Windows,
}

impl Os {
    /// The OS this binary was compiled for.
    pub fn current() -> Os {
        if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }

    /// The frame-cache base directory. Linux: `$XDG_CACHE_HOME/focus-stacker`,
    /// else `~/.cache/focus-stacker`. Windows: `%LOCALAPPDATA%\focus-stacker\cache`.
    pub(crate) fn cache_base(
        self,
        environment: &dyn Fn(&str) -> Option<String>,
    ) -> Result<PathBuf> {
        match self {
            Os::Linux => CacheLocation::base_from(
                environment("XDG_CACHE_HOME").as_deref(),
                environment("HOME").as_deref(),
            ),
            Os::Windows => match environment("LOCALAPPDATA").filter(|value| !value.is_empty()) {
                Some(base) => Ok(Path::new(&base).join("focus-stacker").join("cache")),
                None => Err(Error::Invalid(
                    "no cache directory: LOCALAPPDATA is not set".into(),
                )),
            },
        }
    }

    /// The folder the file browser opens: the argument, else the home folder
    /// (`USERPROFILE` on Windows, `HOME` on Linux), else `.`.
    pub fn start_folder(
        self,
        argument: Option<PathBuf>,
        environment: &dyn Fn(&str) -> Option<String>,
    ) -> PathBuf {
        let home = match self {
            Os::Windows => "USERPROFILE",
            Os::Linux => "HOME",
        };
        argument
            .or_else(|| environment(home).map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    /// Whether an unbuffered open or write failed because the filesystem refuses
    /// direct I/O: `EINVAL` (22) on Linux, `ERROR_INVALID_PARAMETER` (87) on Windows.
    pub(crate) fn direct_io_refused(self, raw_os_error: Option<i32>) -> bool {
        match self {
            Os::Linux => raw_os_error == Some(22),
            Os::Windows => raw_os_error == Some(87),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An environment lookup over a fixed list of variables.
    struct Environment;

    impl Environment {
        /// A lookup that finds the variables in `pairs` and nothing else.
        fn of<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
            move |key| {
                pairs
                    .iter()
                    .find(|(name, _)| *name == key)
                    .map(|(_, value)| value.to_string())
            }
        }
    }

    /// On Windows the cache base is the `focus-stacker` folder under `LOCALAPPDATA`.
    #[test]
    fn windows_cache_base_is_localappdata_focus_stacker_cache() {
        let environment = Environment::of(&[
            ("LOCALAPPDATA", "C:\\Users\\a\\AppData\\Local"),
            ("HOME", "/h"),
        ]);
        let base = Os::Windows.cache_base(&environment).unwrap();
        assert_eq!(
            base,
            Path::new("C:\\Users\\a\\AppData\\Local")
                .join("focus-stacker")
                .join("cache")
        );
    }

    /// Without LOCALAPPDATA the error names the variable.
    #[test]
    fn windows_cache_base_without_localappdata_names_the_variable() {
        let environment = Environment::of(&[("HOME", "/h"), ("XDG_CACHE_HOME", "/x")]);
        let error = Os::Windows.cache_base(&environment).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)));
        assert!(error.to_string().contains("LOCALAPPDATA"));
        let empty = Environment::of(&[("LOCALAPPDATA", "")]);
        assert!(Os::Windows.cache_base(&empty).is_err());
    }

    /// The start folder is the argument, then the home variable of the system, then the dot.
    #[test]
    fn start_folder_is_argument_then_userprofile_or_home_then_dot() {
        let environment = Environment::of(&[("USERPROFILE", "C:\\Users\\a"), ("HOME", "/home/a")]);
        let argument = Some(PathBuf::from("/given"));
        assert_eq!(
            Os::Windows.start_folder(argument.clone(), &environment),
            PathBuf::from("/given")
        );
        assert_eq!(
            Os::Linux.start_folder(argument, &environment),
            PathBuf::from("/given")
        );
        assert_eq!(
            Os::Windows.start_folder(None, &environment),
            PathBuf::from("C:\\Users\\a")
        );
        assert_eq!(
            Os::Linux.start_folder(None, &environment),
            PathBuf::from("/home/a")
        );
        let none = Environment::of(&[]);
        assert_eq!(Os::Windows.start_folder(None, &none), PathBuf::from("."));
        assert_eq!(Os::Linux.start_folder(None, &none), PathBuf::from("."));
        let only_home = Environment::of(&[("HOME", "/home/a")]);
        assert_eq!(
            Os::Windows.start_folder(None, &only_home),
            PathBuf::from(".")
        );
    }

    /// The error code that means direct I/O was refused is 22 on Linux and 87 on Windows.
    #[test]
    fn direct_io_refusal_codes_per_os() {
        assert!(Os::Linux.direct_io_refused(Some(22)));
        assert!(!Os::Linux.direct_io_refused(Some(87)));
        assert!(Os::Windows.direct_io_refused(Some(87)));
        assert!(!Os::Windows.direct_io_refused(Some(22)));
        assert!(!Os::Linux.direct_io_refused(None));
        assert!(!Os::Windows.direct_io_refused(None));
    }

    /// On Linux the cache base follows `XDG_CACHE_HOME`, else `HOME`.
    #[test]
    fn linux_cache_base_matches_xdg_rule() {
        let xdg = Environment::of(&[("XDG_CACHE_HOME", "/x"), ("HOME", "/h")]);
        assert_eq!(
            Os::Linux.cache_base(&xdg).unwrap(),
            Path::new("/x").join("focus-stacker")
        );
        let home = Environment::of(&[("HOME", "/h")]);
        assert_eq!(
            Os::Linux.cache_base(&home).unwrap(),
            Path::new("/h").join(".cache").join("focus-stacker")
        );
        assert!(Os::Linux.cache_base(&Environment::of(&[])).is_err());
    }
}
