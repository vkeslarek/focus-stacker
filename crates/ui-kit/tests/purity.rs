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

/// The banned words found as whole words (identifiers like `text_align` and
/// `focus_handle` are one word), case-insensitive, with the `-s`, `-ed` and
/// `-ing` forms.
fn banned_words(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        let lower = word.to_ascii_lowercase();
        for banned in BANNED {
            let forms = [
                banned.to_string(),
                format!("{banned}s"),
                format!("{banned}ed"),
                format!("{banned}ing"),
            ];
            if forms.contains(&lower) {
                found.push(word.to_string());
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
}
