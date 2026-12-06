//! Rule `names`: every word of a declared identifier is in the vocabulary or the glossary.

use std::collections::BTreeSet;

use crate::file::RustFile;
use crate::glossary::Glossary;
use crate::rule::{Finding, Rule};
use crate::workspace::Workspace;

/// A finding is a declared identifier with a word that is in neither the vocabulary file
/// (`crates/code-rules/vocabulary.txt`) nor the glossary (`docs/glossary.md`).
pub struct Names {
    allowed: BTreeSet<String>,
    short_names: BTreeSet<String>,
    /// The glossary words, whose camel-case spelling is several words (`LibRaw` is `libraw`).
    glossary_words: BTreeSet<String>,
}

impl Names {
    /// The rule for the workspace: its vocabulary file and its glossary. A file that cannot be
    /// read contributes no words, so every guard fails loudly until it exists.
    pub fn load(workspace: &Workspace) -> Names {
        let vocabulary =
            std::fs::read_to_string(Self::vocabulary_path(workspace)).unwrap_or_default();
        let glossary =
            std::fs::read_to_string(workspace.root().join("docs/glossary.md")).unwrap_or_default();
        let mut allowed = Self::vocabulary_words(&vocabulary);
        let glossary_words = Glossary::parse(&glossary).words();
        allowed.extend(glossary_words.iter().flat_map(|word| Self::words_of(word)));
        let short_names = glossary_words
            .iter()
            .filter(|word| word.chars().count() == 1)
            .cloned()
            .collect();
        Names {
            allowed,
            short_names,
            glossary_words: glossary_words.into_iter().collect(),
        }
    }

    /// The rule with exactly `words` allowed.
    pub fn from_words(words: &[&str]) -> Names {
        Names {
            allowed: words.iter().map(|word| word.to_string()).collect(),
            short_names: words
                .iter()
                .filter(|word| word.chars().count() == 1)
                .map(|word| word.to_string())
                .collect(),
            glossary_words: words.iter().map(|word| word.to_string()).collect(),
        }
    }

    /// The place of the vocabulary file.
    pub fn vocabulary_path(workspace: &Workspace) -> std::path::PathBuf {
        workspace.root().join("crates/code-rules/vocabulary.txt")
    }

    /// The words of a vocabulary file: one per line, `#` starts a comment.
    pub fn vocabulary_words(text: &str) -> BTreeSet<String> {
        text.lines()
            .map(|line| line.split('#').next().unwrap_or("").trim().to_lowercase())
            .filter(|word| !word.is_empty())
            .collect()
    }

    /// The lowercase words of `identifier`: split at `_`, at a lower-to-upper change and after a
    /// run of capitals (`BGRAImage` is `bgra` and `image`). Digits are dropped, and so are
    /// number-type names such as `u16` and `f32`.
    pub fn words_of(identifier: &str) -> Vec<String> {
        let mut words = Vec::new();
        for segment in identifier.trim_start_matches("r#").split('_') {
            words.extend(Self::words_of_segment(segment));
        }
        words
    }

    /// The words of one `_`-free segment.
    fn words_of_segment(segment: &str) -> Vec<String> {
        let characters: Vec<char> = segment.chars().collect();
        let mut words = Vec::new();
        let mut current = String::new();
        for (index, &character) in characters.iter().enumerate() {
            if !character.is_alphabetic() {
                Self::close(&mut current, &mut words, character.is_ascii_digit());
                continue;
            }
            let after_lower = index > 0 && characters[index - 1].is_lowercase();
            let ends_capital_run = index > 0
                && characters[index - 1].is_uppercase()
                && character.is_uppercase()
                && characters
                    .get(index + 1)
                    .is_some_and(|next| next.is_lowercase());
            if character.is_uppercase() && (after_lower || ends_capital_run) {
                Self::close(&mut current, &mut words, false);
            }
            current.extend(character.to_lowercase());
        }
        Self::close(&mut current, &mut words, false);
        words
    }

    /// Ends the word being built. A single `u`, `i` or `f` closed by a digit is the start of a
    /// number type (`u16`) and is dropped.
    fn close(current: &mut String, words: &mut Vec<String>, digit_follows: bool) {
        let number_type = digit_follows && matches!(current.as_str(), "u" | "i" | "f");
        if !current.is_empty() && !number_type {
            words.push(std::mem::take(current));
        }
        current.clear();
    }

    /// The words of `identifier` that are not allowed. A name that is one letter long is allowed
    /// only when the glossary lists it as a short name; the letter `a` as a word of a longer
    /// name is the article, as in `a_stale_line_fails`. Camel-case words whose join is a glossary
    /// word count as that word (`LibRaw` is `libraw`).
    pub fn unknown_words(&self, identifier: &str) -> Vec<String> {
        let words = Self::words_of(identifier);
        let single_character = words.len() == 1 && words[0].chars().count() == 1;
        if single_character {
            let known = self.short_names.contains(&words[0]);
            return if known { Vec::new() } else { words };
        }
        let mut unknown = Vec::new();
        for segment in identifier.trim_start_matches("r#").split('_') {
            self.add_unknown_of_segment(&Self::words_of_segment(segment), &mut unknown);
        }
        unknown
    }

    /// Adds to `unknown` the words of one `_`-free segment that are not allowed. Two adjacent
    /// words whose join is a glossary word count as that word: `LibRaw` is `libraw`.
    fn add_unknown_of_segment(&self, words: &[String], unknown: &mut Vec<String>) {
        let mut index = 0;
        while index < words.len() {
            let joined = words
                .get(index + 1)
                .map(|next| format!("{}{next}", words[index]));
            if joined.is_some_and(|word| self.glossary_words.contains(&word)) {
                index += 2;
                continue;
            }
            if !self.allowed.contains(&words[index]) {
                unknown.push(words[index].clone());
            }
            index += 1;
        }
    }
}

impl Rule for Names {
    fn name(&self) -> &str {
        "names"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .identifiers
            .iter()
            .filter(|identifier| !identifier.name.starts_with('_'))
            .filter_map(|identifier| {
                let unknown = self.unknown_words(&identifier.name);
                if unknown.is_empty() {
                    return None;
                }
                Some(Finding::new(
                    file,
                    identifier.path.clone(),
                    format!(
                        "`{}` uses {}; write whole words that are in vocabulary.txt or the glossary",
                        identifier.name,
                        unknown
                            .iter()
                            .map(|word| format!("`{word}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ))
            })
            .collect()
    }
}
