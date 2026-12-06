//! Command-line options handled before the window opens: `--version` and
//! `--licenses`. Anything else falls through to the GUI.

use stacker_core::api::LibraryVersions;
use std::io::Write;

/// The third-party notices of this build.
const NOTICES: &str = include_str!(concat!(env!("OUT_DIR"), "/notices.txt"));

/// Runs the option named by `args` (without the program name), writing to
/// `out`. Returns the exit code, or `None` when the arguments are not for the
/// CLI.
pub fn run(args: &[String], out: &mut dyn Write) -> Option<i32> {
    run_with(args, NOTICES, out)
}

fn run_with(args: &[String], notices: &str, out: &mut dyn Write) -> Option<i32> {
    let text = match args.first().map(String::as_str) {
        Some("--version") => {
            let v = LibraryVersions::current();
            format!(
                "focus-stacker {}\nLibRaw {}\nlibvips {}\nOpenCV {}\n",
                env!("CARGO_PKG_VERSION"),
                v.libraw,
                v.libvips,
                v.opencv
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

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn version_prints_app_and_three_library_versions() {
        let mut out = Vec::new();
        let code = run(&args(&["--version"]), &mut out);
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
                version.starts_with(|c: char| c.is_ascii_digit()) && version.contains('.'),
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

    #[test]
    fn licenses_prints_embedded_notices() {
        let mut out = Vec::new();
        let code = run_with(&args(&["--licenses"]), "NOTICE-A\nNOTICE-B\n", &mut out);
        assert_eq!(code, Some(0));
        assert_eq!(String::from_utf8(out).unwrap(), "NOTICE-A\nNOTICE-B\n");
        // The build embeds a non-empty text.
        let mut dev = Vec::new();
        assert_eq!(run(&args(&["--licenses"]), &mut dev), Some(0));
        assert!(!dev.is_empty());
    }

    #[test]
    fn other_args_fall_through_to_gui() {
        for a in [
            args(&[]),
            args(&["/some/folder"]),
            args(&["--theme", "light"]),
            args(&["--window-size", "100x100"]),
        ] {
            let mut out = Vec::new();
            assert_eq!(run(&a, &mut out), None, "{a:?}");
            assert!(out.is_empty());
        }
    }
}
