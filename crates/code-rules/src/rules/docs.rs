//! The documentation rules: `missing_docs`, `file_headers` and `doc_code_blocks`.

use crate::facts::ItemKind;
use crate::file::RustFile;
use crate::rule::{Finding, Rule};

/// Rule `missing_docs`: a finding is an item without a `///` comment. Methods of a trait `impl`
/// and private fields are exempt (decision D5), and so is anything inside a function body.
pub struct MissingDocs;

impl Rule for MissingDocs {
    fn name(&self) -> &str {
        "missing_docs"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .items
            .iter()
            .filter(|item| {
                let private_field = item.kind == ItemKind::Field && !item.public;
                !item.has_doc && !item.in_trait_impl && !item.in_function && !private_field
            })
            .map(|item| {
                Finding::new(
                    file,
                    item.path.clone(),
                    "add a `///` line that says what it is for",
                )
            })
            .collect()
    }
}

/// Rule `file_headers`: a finding is a `.rs` file that does not open with `//!`.
pub struct FileHeaders;

impl Rule for FileHeaders {
    fn name(&self) -> &str {
        "file_headers"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        if file.opens_with_header() {
            return Vec::new();
        }
        vec![Finding::new(
            file,
            "(file)",
            "open the file with a `//!` header",
        )]
    }
}

/// Rule `doc_code_blocks`: a finding is a fenced block in a doc comment whose language is not
/// `text`, because a doc test would compile it.
pub struct DocCodeBlocks;

impl Rule for DocCodeBlocks {
    fn name(&self) -> &str {
        "doc_code_blocks"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        let mut findings = Vec::new();
        let mut open_marker: Option<&str> = None;
        for line in &file.facts().doc_lines {
            let text = line.text.trim().trim_start_matches('*').trim();
            let Some(marker) = Self::fence_marker(text) else {
                continue;
            };
            match open_marker {
                Some(open) if open == marker => open_marker = None,
                Some(_) => {}
                None => {
                    open_marker = Some(marker);
                    let language = text.trim_start_matches(marker.chars().next().unwrap_or('`'));
                    if language.trim() != "text" {
                        findings.push(Finding::new(
                            file,
                            line.owner.clone(),
                            "a doc code block must be marked `text`, so no doc test compiles it",
                        ));
                    }
                }
            }
        }
        findings
    }
}

impl DocCodeBlocks {
    /// The fence a doc line opens or closes: three backticks or three tildes.
    fn fence_marker(text: &str) -> Option<&'static str> {
        if text.starts_with("```") {
            Some("```")
        } else if text.starts_with("~~~") {
            Some("~~~")
        } else {
            None
        }
    }
}
