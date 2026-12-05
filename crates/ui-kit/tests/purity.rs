//! CMP AC 1 (AD-007): the kit has no core dependency and no domain words.

use std::fs;
use std::path::{Path, PathBuf};

const BANNED: [&str; 8] = [
    "stack", "focus", "fusion", "outlier", "align", "bracket", "tiff", "raw",
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// gpui's own API names, which hold a banned word as a part. Only these identifiers may.
const GPUI_NAMES: [&str; 6] = [
    "focus_handle",
    "track_focus",
    "FocusHandle",
    "text_align",
    "TextAlign",
    "focus_visible",
];

/// The parts of an identifier: split on `_` and on camelCase boundaries
/// (`FocusStackPanel` is `Focus`, `Stack`, `Panel`; `RAWFile` is `RAW`, `File`).
fn parts(ident: &str) -> Vec<String> {
    let mut out = Vec::new();
    for piece in ident.split('_') {
        let chars: Vec<char> = piece.chars().collect();
        let mut current = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let boundary = i > 0
                && c.is_ascii_uppercase()
                && (chars[i - 1].is_ascii_lowercase()
                    || chars[i - 1].is_ascii_digit()
                    || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase())
                        && chars[i - 1].is_ascii_uppercase());
            if boundary && !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            current.push(c);
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    out
}

/// The banned words found in `text`: every identifier is split into its snake_case and CamelCase
/// parts, and each part is tested case-insensitively with the `-s`, `-ed` and `-ing` forms. The
/// gpui API names in [`GPUI_NAMES`] are the only identifiers exempt.
fn banned_words(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        if GPUI_NAMES.contains(&word) {
            continue;
        }
        for part in parts(word) {
            let lower = part.to_ascii_lowercase();
            for banned in BANNED {
                let forms = [
                    banned.to_string(),
                    format!("{banned}s"),
                    format!("{banned}ed"),
                    format!("{banned}ing"),
                ];
                if forms.contains(&lower) {
                    found.push(part.clone());
                }
            }
        }
    }
    found
}

#[test]
fn kit_has_no_core_dependency_or_domain_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        !manifest.contains("stacker-core") && !manifest.contains("stacker_core"),
        "ui-kit must not depend on the core crate"
    );
    assert_eq!(banned_words(&manifest), Vec::<String>::new(), "Cargo.toml");

    let mut files = Vec::new();
    rust_files(&root.join("src"), &mut files);
    rust_files(&root.join("examples"), &mut files);
    assert!(!files.is_empty(), "the kit has sources to check");
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        assert!(
            !text.contains("stacker_core"),
            "{} imports the core crate",
            file.display()
        );
        assert_eq!(
            banned_words(&text),
            Vec::<String>::new(),
            "domain words in {}",
            file.display()
        );
    }
}

#[test]
fn purity_scan_catches_a_domain_word() {
    assert_eq!(
        banned_words("a Focus stacking RAW file"),
        ["Focus", "stacking", "RAW"]
    );
    assert!(banned_words("draw the text_align and focus_handle fields").is_empty());
    // A domain word inside an identifier is caught, in snake_case and in CamelCase.
    assert_eq!(banned_words("let stack_view = 1;"), ["stack"]);
    assert_eq!(banned_words("struct FocusStackPanel;"), ["Focus", "Stack"]);
    assert_eq!(banned_words("fn load_raw_frame()"), ["raw"]);
    assert_eq!(banned_words("RAWFile"), ["RAW"]);
    assert_eq!(banned_words("TiffReader"), ["Tiff"]);
    // The exemption is the named gpui API only, not any identifier with a banned part.
    assert_eq!(banned_words("focus_handle_of_stack"), ["focus", "stack"]);
    assert!(banned_words("rawness crawl drawn").is_empty());
}
