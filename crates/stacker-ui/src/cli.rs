//! Command-line options handled before the window opens: `--version` and
//! `--licenses`. Anything else falls through to the GUI.

use stacker_core::api::LibraryVersions;
use std::io::Write;

/// The third-party notices of this build.
const NOTICES: &str = include_str!(concat!(env!("OUT_DIR"), "/notices.txt"));

/// The command-line options handled before the window opens.
pub struct CommandLine;

impl CommandLine {
    /// Runs the option named by `arguments` (without the program name), writing to
    /// `out`. Returns the exit code, or `None` when the arguments are not for the
    /// CLI.
    pub fn run(arguments: &[String], out: &mut dyn Write) -> Option<i32> {
        Self::run_with(arguments, NOTICES, out)
    }

    /// `run` with the third-party notices given, so a test can pass its own.
    fn run_with(arguments: &[String], notices: &str, out: &mut dyn Write) -> Option<i32> {
        let text = match arguments.first().map(String::as_str) {
            Some("--version") => {
                let versions = LibraryVersions::current();
                format!(
                    "focus-stacker {}\nLibRaw {}\nlibvips {}\nOpenCV {}\n",
                    env!("CARGO_PKG_VERSION"),
                    versions.libraw,
                    versions.libvips,
                    versions.opencv
                )
            }
            Some("--licenses") => notices.to_owned(),
            _ => return None,
        };
        Some(
            if out.write_all(text.as_bytes()).is_ok() && out.flush().is_ok() {
                0
            } else {
                1
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Command-line arguments as the owned strings `run` takes.
    struct Arguments;

    impl Arguments {
        /// The arguments `words` names.
        fn of(words: &[&str]) -> Vec<String> {
            words.iter().map(|word| word.to_string()).collect()
        }
    }

    /// The version text names the application and three library versions.
    #[test]
    fn version_prints_application_and_three_library_versions() {
        let mut out = Vec::new();
        let code = CommandLine::run(&Arguments::of(&["--version"]), &mut out);
        assert_eq!(code, Some(0));
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{text}");
        assert_eq!(
            lines[0],
            format!("focus-stacker {}", env!("CARGO_PKG_VERSION"))
        );
        for (line, name) in lines[1..].iter().zip(["LibRaw", "libvips", "OpenCV"]) {
            let version = line
                .strip_prefix(&format!("{name} "))
                .unwrap_or_else(|| panic!("{line:?} does not start with {name}"));
            assert!(
                version.starts_with(|character: char| character.is_ascii_digit())
                    && version.contains('.'),
                "{name} version {version:?} is not a version number"
            );
        }
        // The libraries named are the ones that are loaded.
        assert_eq!(
            lines[1],
            format!("LibRaw {}", LibraryVersions::current().libraw)
        );
        assert!(lines[3].starts_with("OpenCV 4."), "{}", lines[3]);
    }

    /// `--licenses` prints the embedded notices and returns exit code 0.
    #[test]
    fn licenses_prints_embedded_notices() {
        let mut out = Vec::new();
        let code = CommandLine::run_with(
            &Arguments::of(&["--licenses"]),
            "NOTICE-A\nNOTICE-B\n",
            &mut out,
        );
        assert_eq!(code, Some(0));
        assert_eq!(String::from_utf8(out).unwrap(), "NOTICE-A\nNOTICE-B\n");
        // The build embeds a non-empty text.
        let mut embedded = Vec::new();
        assert_eq!(
            CommandLine::run(&Arguments::of(&["--licenses"]), &mut embedded),
            Some(0)
        );
        assert!(!embedded.is_empty());
    }

    /// Other arguments fall through to the window.
    #[test]
    fn other_arguments_fall_through_to_the_window() {
        for arguments in [
            Arguments::of(&[]),
            Arguments::of(&["/some/folder"]),
            Arguments::of(&["--theme", "light"]),
            Arguments::of(&["--window-size", "100x100"]),
        ] {
            let mut out = Vec::new();
            assert_eq!(
                CommandLine::run(&arguments, &mut out),
                None,
                "{a:?}",
                a = arguments
            );
            assert!(out.is_empty());
        }
    }
}
