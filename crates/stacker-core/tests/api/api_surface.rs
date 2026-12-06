//! The facade's public surface against `docs/api-facade.md` "Core API Facade" (API AC 1
//! and 2): the same items with the same fields, variants and signatures, and
//! no worker type in any of them. Both sides are read as text: the doc's
//! Rust blocks and the sources of `src/api`.

use std::collections::BTreeSet;
use std::path::PathBuf;

/// Reads the facade's public surface as text: from the design document and from `src/api`.
struct FacadeText;

impl FacadeText {
    /// The contents of the file at `relative`, a path from the crate root.
    fn read(relative: &str) -> String {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// The facade and view-data sections of `docs/api-facade.md`: every ```rust block between
    /// "## Core API Facade" and "### Boundary rules".
    fn design_code() -> String {
        let document = Self::read("../../docs/api-facade.md");
        let from = document
            .find("## Core API Facade")
            .expect("the facade section");
        let to = document
            .find("### Boundary rules")
            .expect("the boundary rules");
        let mut code = String::new();
        let mut inside = false;
        for line in document[from..to].lines() {
            if line.trim_start().starts_with("```") {
                inside = !inside;
            } else if inside {
                code.push_str(line);
                code.push('\n');
            }
        }
        code
    }

    /// The sources of the facade: `src/api/mod.rs` and `src/api/view.rs`.
    fn api_source() -> String {
        format!(
            "{}\n{}",
            Self::read("src/api/mod.rs"),
            Self::read("src/api/view.rs")
        )
    }

    /// Comments and attributes removed; the `testkit`-gated items marked `@testkit`.
    fn strip(source: &str) -> String {
        let characters: Vec<char> = source.chars().collect();
        let mut out = String::new();
        let mut index = 0;
        while index < characters.len() {
            if characters[index] == '/' && characters.get(index + 1) == Some(&'/') {
                while index < characters.len() && characters[index] != '\n' {
                    index += 1;
                }
            } else if characters[index] == '/' && characters.get(index + 1) == Some(&'*') {
                index += 2;
                while index + 1 < characters.len()
                    && !(characters[index] == '*' && characters[index + 1] == '/')
                {
                    index += 1;
                }
                index += 2;
            } else if characters[index] == '#' && characters.get(index + 1) == Some(&'[') {
                let (mut depth, start) = (0, index);
                while index < characters.len() {
                    match characters[index] {
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    index += 1;
                }
                let attribute: String = characters[start..=index.min(characters.len() - 1)]
                    .iter()
                    .collect();
                if attribute.contains("feature = \"testkit\"") {
                    out.push_str(" @testkit ");
                }
                index += 1;
            } else {
                out.push(characters[index]);
                index += 1;
            }
        }
        out
    }

    /// Removes whitespace and every `path::` prefix, so `std::path::PathBuf` and
    /// `PathBuf` read the same, and a trailing comma before a closer.
    fn normalise(text: &str) -> String {
        let mut out = String::new();
        let mut word = String::new();
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            if character.is_alphanumeric() || character == '_' {
                word.push(character);
            } else if character == ':' && characters.peek() == Some(&':') && !word.is_empty() {
                characters.next();
                word.clear();
            } else {
                out.push_str(&word);
                word.clear();
                if !character.is_whitespace() {
                    out.push(character);
                } else if out
                    .chars()
                    .last()
                    .is_some_and(|last| last.is_alphanumeric())
                {
                    // keep a separator between two words
                    if characters.peek().is_some_and(|next| next.is_alphanumeric()) {
                        out.push(' ');
                    }
                }
            }
        }
        out.push_str(&word);
        out.replace(",}", "}").replace(",)", ")").replace(",>", ">")
    }

    /// The text up to the closer matching the opener at `open`, and the index after it.
    fn balanced(text: &[char], open: usize) -> (String, usize) {
        let (opener, closer) = match text[open] {
            '{' => ('{', '}'),
            '(' => ('(', ')'),
            _ => ('[', ']'),
        };
        let mut depth = 0;
        let mut index = open;
        while index < text.len() {
            if text[index] == opener {
                depth += 1;
            } else if text[index] == closer {
                depth -= 1;
                if depth == 0 {
                    return (text[open + 1..index].iter().collect(), index + 1);
                }
            }
            index += 1;
        }
        panic!("unbalanced {opener}");
    }

    /// Splits at commas that are not inside `()`, `{}`, `[]` or `<>`.
    fn top_level(text: &str) -> Vec<String> {
        let (mut parts, mut depth, mut current) = (Vec::new(), 0i32, String::new());
        let mut previous = ' ';
        for character in text.chars() {
            match character {
                '(' | '{' | '[' | '<' => depth += 1,
                ')' | '}' | ']' => depth -= 1,
                '>' if previous != '-' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(std::mem::take(&mut current));
                    previous = character;
                    continue;
                }
                _ => {}
            }
            current.push(character);
            previous = character;
        }
        parts.push(current);
        parts
            .into_iter()
            .map(|part| part.trim().to_owned())
            .filter(|part| !part.is_empty())
            .collect()
    }

    /// `pub fn name(args) -> ret` of an impl body, without bodies.
    fn public_functions(body: &str) -> BTreeSet<String> {
        let text: Vec<char> = body.chars().collect();
        let mut out = BTreeSet::new();
        let mut index = 0;
        while index + 7 < text.len() {
            let rest: String = text[index..index + 7].iter().collect();
            if rest == "pub fn " && (index == 0 || !text[index - 1].is_alphanumeric()) {
                let open = (index..text.len())
                    .find(|&position| text[position] == '(')
                    .unwrap();
                let (_, after_arguments) = Self::balanced(&text, open);
                let end = (after_arguments..text.len())
                    .find(|&position| text[position] == '{' || text[position] == ';')
                    .unwrap();
                let signature: String = text[index..end].iter().collect();
                out.insert(format!("Stacker::{}", Self::normalise(&signature)));
                index = if text[end] == '{' {
                    Self::balanced(&text, end).1
                } else {
                    end
                };
            } else {
                index += 1;
            }
        }
        out
    }

    /// The public surface of `source` as descriptors: `struct`, `enum`, `type`, `use`, the
    /// `pub fn`s of `impl Stacker` and the heads of public trait impls.
    fn surface(source: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        let mut scanner = SurfaceScanner {
            text: Self::strip(source).chars().collect(),
            items: BTreeSet::new(),
            impls: BTreeSet::new(),
            skip_next: false,
        };
        scanner.scan();
        (scanner.items, scanner.impls)
    }
}

/// The scan of the stripped source of the facade for its public items.
struct SurfaceScanner {
    /// The stripped source.
    text: Vec<char>,
    /// The descriptors of the items and of the `pub fn`s of `impl Stacker`.
    items: BTreeSet<String>,
    /// The heads of the trait impls.
    impls: BTreeSet<String>,
    /// Whether the next item is `testkit`-gated and so left out.
    skip_next: bool,
}

impl SurfaceScanner {
    /// Reads the whole text, recording every public item.
    fn scan(&mut self) {
        let mut index = 0;
        while index < self.text.len() {
            if self.text[index] == '@' && self.word_at(index + 1, "testkit") {
                self.skip_next = true;
                index += 8;
                continue;
            }
            let at_start = index == 0
                || !(self.text[index - 1].is_alphanumeric() || self.text[index - 1] == '_');
            if at_start
                && (self.word_at(index, "pub") || self.word_at(index, "impl"))
                && let Some(next) = self.record_item_at(index)
            {
                index = next;
                continue;
            }
            index += 1;
        }
    }

    /// Whether `word` starts at `index` as a whole word.
    fn word_at(&self, index: usize, word: &str) -> bool {
        let text = &self.text;
        text[index..]
            .iter()
            .take(word.len() + 1)
            .collect::<String>()
            == format!("{word} ")
            || text[index..].iter().take(word.len()).collect::<String>() == word
                && text
                    .get(index + word.len())
                    .is_some_and(|character| !character.is_alphanumeric() && *character != '_')
    }

    /// Records the item whose head starts at `index`; returns where to go on, or `None` when
    /// the head is not a public item that this scan records.
    fn record_item_at(&mut self, index: usize) -> Option<usize> {
        let head_end = (index..self.text.len())
            .find(|&position| matches!(self.text[position], '{' | ';' | '('))
            .unwrap_or(self.text.len());
        let head: String = self.text[index..head_end].iter().collect();
        let head = head.trim().to_owned();
        // `pub(crate)` and the like are not public.
        if head.starts_with("pub(") {
            return None;
        }
        let skipped = std::mem::take(&mut self.skip_next);
        let opens_body = self.text.get(head_end) == Some(&'{');
        if head.starts_with("pub struct") || head.starts_with("pub enum") {
            if opens_body {
                return Some(self.record_type(&head, head_end, skipped));
            }
        } else if head.starts_with("impl") {
            if opens_body {
                return Some(self.record_impl(&head, head_end, skipped));
            }
        } else if !skipped && (head.starts_with("pub type") || head.starts_with("pub use")) {
            return Some(self.record_alias(index));
        }
        None
    }

    /// Records a struct or enum whose body opens at `head_end`: its head and its public
    /// members (every variant of an enum), sorted. Returns the index after the body.
    fn record_type(&mut self, head: &str, head_end: usize, skipped: bool) -> usize {
        let (body, next) = FacadeText::balanced(&self.text, head_end);
        if !skipped {
            let is_enum = head.starts_with("pub enum");
            let mut members: Vec<String> = FacadeText::top_level(&body)
                .into_iter()
                .filter_map(|member| {
                    if is_enum {
                        Some(member)
                    } else {
                        member.strip_prefix("pub ").map(str::to_owned)
                    }
                })
                .map(|member| FacadeText::normalise(&member))
                .collect();
            members.sort();
            self.items.insert(format!(
                "{}{{{}}}",
                FacadeText::normalise(head),
                members.join(",")
            ));
        }
        next
    }

    /// Records an impl whose body opens at `head_end`: the head of a trait impl, or the public
    /// functions of `impl Stacker`. Returns the index after the body.
    fn record_impl(&mut self, head: &str, head_end: usize, skipped: bool) -> usize {
        let (body, next) = FacadeText::balanced(&self.text, head_end);
        let normalised = FacadeText::normalise(head);
        if normalised.contains("for") && !skipped {
            self.impls.insert(normalised);
        } else if normalised == "impl Stacker" && !skipped {
            self.items.extend(FacadeText::public_functions(&body));
        }
        next
    }

    /// Records the `pub type` or `pub use` that starts at `index`. Returns the index of its `;`.
    fn record_alias(&mut self, index: usize) -> usize {
        let end = (index..self.text.len())
            .find(|&position| self.text[position] == ';')
            .unwrap();
        let whole: String = self.text[index..end].iter().collect();
        self.items.insert(FacadeText::normalise(&whole));
        end
    }
}

/// The facade items in `src/api` are the items of `docs/api-facade.md`, with the same fields, variants and signatures, and the parser finds at least 60 items on each side (API AC 1).
#[test]
fn api_surface_matches_design() {
    let (design, _) = FacadeText::surface(&FacadeText::design_code());
    let (source, _) = FacadeText::surface(&FacadeText::api_source());
    assert!(
        design.len() > 60 && source.len() > 60,
        "the parser found the items: design {}, source {}",
        design.len(),
        source.len()
    );
    for needle in [
        "Stacker::pub fn execute(",
        "Stacker::pub fn drag_preview(",
        "pub enum Command{",
        "pub struct WizardView{",
    ] {
        assert!(
            source
                .iter()
                .any(|descriptor| descriptor.starts_with(needle)),
            "the api surface lacks {needle}"
        );
    }
    let missing: Vec<_> = design.difference(&source).collect();
    let extra: Vec<_> = source.difference(&design).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "docs/api-facade.md has but the api lacks:\n{missing:#?}\nthe api has but docs/api-facade.md lacks:\n{extra:#?}"
    );
}

/// API AC 2: no type of a worker module appears in a public signature of
/// the facade, in a field of its view-data or in a public trait impl.
#[test]
fn api_surface_names_no_worker_type() {
    let (items, impls) = FacadeText::surface(&FacadeText::api_source());
    let forbidden_paths = [
        "session", "wizard", "stack", "outlier", "jobs", "align", "fusion", "io", "grouping",
    ];
    let forbidden_types = [
        "Session",
        "SessionError",
        "Wizard",
        "WizardError",
        "WizardFrame",
        "BatchState",
        "BatchEvent",
        "GroupRun",
        "GroupRunState",
        "CancelToken",
        "EventSink",
        "GroupAnalysis",
        "FrameAnalysis",
        "StackSettings",
        "Rgba8",
    ];
    // The raw source of the public items keeps the module paths that `norm` removes.
    let raw = FacadeText::strip(&FacadeText::api_source());
    for descriptor in items.iter().chain(impls.iter()) {
        let words: Vec<&str> = descriptor
            .split(|character: char| !(character.is_alphanumeric() || character == '_'))
            .filter(|word| !word.is_empty())
            .collect();
        for forbidden_type in forbidden_types {
            assert!(
                !words.contains(&forbidden_type),
                "worker type {forbidden_type} in a public item: {descriptor}"
            );
        }
    }
    for line in raw.lines().filter(|line| {
        let line = line.trim_start();
        line.starts_with("pub use") || line.starts_with("pub fn") || line.starts_with("pub type")
    }) {
        for module in forbidden_paths {
            assert!(
                !line.contains(&format!("{module}::")),
                "worker module {module} in a public line: {line}"
            );
        }
    }
    // The view-data file never names a worker module, in a `use` or a field.
    for line in FacadeText::strip(&FacadeText::read("src/api/view.rs")).lines() {
        for module in forbidden_paths {
            assert!(
                !line.contains(&format!("{module}::")),
                "view.rs names a worker module: {line}"
            );
        }
    }
}
