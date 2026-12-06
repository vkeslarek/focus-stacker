//! CMP AC 1 (AD-007): the kit has no core dependency and no domain words.

use std::fs;
use std::path::{Path, PathBuf};

/// The domain words the kit may not use.
const BANNED: [&str; 8] = [
    "stack", "focus", "fusion", "outlier", "align", "bracket", "tiff", "raw",
];

/// gpui's own API names, which hold a banned word as a part. Only these identifiers may.
const GPUI_NAMES: [&str; 6] = [
    "focus_handle",
    "track_focus",
    "FocusHandle",
    "text_align",
    "TextAlign",
    "focus_visible",
];

/// The scan for domain words in the kit's sources.
struct PurityScan;

impl PurityScan {
    /// Adds every `.rs` file below `folder` to `found`.
    fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                Self::rust_files(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }

    /// The parts of an identifier: split on `_` and on camelCase boundaries
    /// (`FocusStackPanel` is `Focus`, `Stack`, `Panel`; `RAWFile` is `RAW`, `File`).
    fn parts(identifier: &str) -> Vec<String> {
        let mut found = Vec::new();
        for piece in identifier.split('_') {
            let characters: Vec<char> = piece.chars().collect();
            let mut current = String::new();
            for (index, &character) in characters.iter().enumerate() {
                let boundary = index > 0
                    && character.is_ascii_uppercase()
                    && (characters[index - 1].is_ascii_lowercase()
                        || characters[index - 1].is_ascii_digit()
                        || characters
                            .get(index + 1)
                            .is_some_and(|next| next.is_ascii_lowercase())
                            && characters[index - 1].is_ascii_uppercase());
                if boundary && !current.is_empty() {
                    found.push(std::mem::take(&mut current));
                }
                current.push(character);
            }
            if !current.is_empty() {
                found.push(current);
            }
        }
        found
    }

    /// The banned words found in `text`: every identifier is split into its snake_case and
    /// CamelCase parts, and each part is tested case-insensitively with the `-s`, `-ed` and
    /// `-ing` forms. The gpui API names in `GPUI_NAMES` are the only identifiers exempt.
    fn banned_words(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for word in
            text.split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
        {
            if GPUI_NAMES.contains(&word) {
                continue;
            }
            for part in Self::parts(word) {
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
}

/// The kit has no dependency on the core crate, and no source, example or manifest of it holds a
/// domain word.
#[test]
fn kit_has_no_core_dependency_or_domain_words() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(
        !manifest.contains("stacker-core") && !manifest.contains("stacker_core"),
        "ui-kit must not depend on the core crate"
    );
    assert_eq!(
        PurityScan::banned_words(&manifest),
        Vec::<String>::new(),
        "Cargo.toml"
    );

    let mut files = Vec::new();
    PurityScan::rust_files(&root.join("src"), &mut files);
    PurityScan::rust_files(&root.join("examples"), &mut files);
    // The fixtures crate of the kit is part of the kit.
    let fixtures = root.join("../ui-kit-fixtures");
    PurityScan::rust_files(&fixtures.join("src"), &mut files);
    let fixtures_manifest = fs::read_to_string(fixtures.join("Cargo.toml")).unwrap();
    assert!(
        !fixtures_manifest.contains("stacker-core") && !fixtures_manifest.contains("stacker_core"),
        "ui-kit-fixtures must not depend on the core crate"
    );
    assert_eq!(
        PurityScan::banned_words(&fixtures_manifest),
        Vec::<String>::new(),
        "ui-kit-fixtures Cargo.toml"
    );
    assert!(!files.is_empty(), "the kit has sources to check");
    for file in files {
        let text = fs::read_to_string(&file).unwrap();
        assert!(
            !text.contains("stacker_core"),
            "{} imports the core crate",
            file.display()
        );
        assert_eq!(
            PurityScan::banned_words(&text),
            Vec::<String>::new(),
            "domain words in {}",
            file.display()
        );
    }
}

/// The scan catches a domain word in a sentence and inside snake_case and CamelCase
/// identifiers, exempts only the gpui API names, and leaves other words that merely contain one.
#[test]
fn purity_scan_catches_a_domain_word() {
    assert_eq!(
        PurityScan::banned_words("a Focus stacking RAW file"),
        ["Focus", "stacking", "RAW"]
    );
    assert!(PurityScan::banned_words("draw the text_align and focus_handle fields").is_empty());
    // A domain word inside an identifier is caught, in snake_case and in CamelCase.
    assert_eq!(PurityScan::banned_words("let stack_view = 1;"), ["stack"]);
    assert_eq!(
        PurityScan::banned_words("struct FocusStackPanel;"),
        ["Focus", "Stack"]
    );
    assert_eq!(PurityScan::banned_words("fn load_raw_frame()"), ["raw"]);
    assert_eq!(PurityScan::banned_words("RAWFile"), ["RAW"]);
    assert_eq!(PurityScan::banned_words("TiffReader"), ["Tiff"]);
    // The exemption is the named gpui API only, not any identifier with a banned part.
    assert_eq!(
        PurityScan::banned_words("focus_handle_of_stack"),
        ["focus", "stack"]
    );
    assert!(PurityScan::banned_words("rawness crawl drawn").is_empty());
}
