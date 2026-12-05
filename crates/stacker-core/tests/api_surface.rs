//! The facade's public surface against design.md "Core API Facade" (API AC 1
//! and 2): the same items with the same fields, variants and signatures, and
//! no worker type in any of them. Both sides are read as text: the design's
//! Rust blocks and the sources of `src/api`.

use std::collections::BTreeSet;
use std::path::PathBuf;

fn read(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The design's facade and view-data sections: every ```rust block between
/// "## Core API Facade" and "### Boundary rules".
fn design_code() -> String {
    let doc = read("../../.specs/features/ui-design-system/design.md");
    let from = doc.find("## Core API Facade").expect("the facade section");
    let to = doc.find("### Boundary rules").expect("the boundary rules");
    let mut code = String::new();
    let mut inside = false;
    for line in doc[from..to].lines() {
        if line.trim_start().starts_with("```") {
            inside = !inside;
        } else if inside {
            code.push_str(line);
            code.push('\n');
        }
    }
    code
}

/// Comments and attributes removed; the `testkit`-gated items marked `@testkit`.
fn strip(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if b[i] == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
        } else if b[i] == '#' && b.get(i + 1) == Some(&'[') {
            let (mut depth, start) = (0, i);
            while i < b.len() {
                match b[i] {
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            let attr: String = b[start..=i.min(b.len() - 1)].iter().collect();
            if attr.contains("feature = \"testkit\"") {
                out.push_str(" @testkit ");
            }
            i += 1;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// Removes whitespace and every `path::` prefix, so `std::path::PathBuf` and
/// `PathBuf` read the same, and a trailing comma before a closer.
fn norm(s: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
        } else if c == ':' && chars.peek() == Some(&':') && !word.is_empty() {
            chars.next();
            word.clear();
        } else {
            out.push_str(&word);
            word.clear();
            if !c.is_whitespace() {
                out.push(c);
            } else if out.chars().last().is_some_and(|l| l.is_alphanumeric()) {
                // keep a separator between two words
                if chars.peek().is_some_and(|n| n.is_alphanumeric()) {
                    out.push(' ');
                }
            }
        }
    }
    out.push_str(&word);
    out.replace(",}", "}").replace(",)", ")").replace(",>", ">")
}

/// The text up to the `close` matching the opener at `open`, and the index after it.
fn balanced(s: &[char], open: usize) -> (String, usize) {
    let (o, c) = match s[open] {
        '{' => ('{', '}'),
        '(' => ('(', ')'),
        _ => ('[', ']'),
    };
    let mut depth = 0;
    let mut i = open;
    while i < s.len() {
        if s[i] == o {
            depth += 1;
        } else if s[i] == c {
            depth -= 1;
            if depth == 0 {
                return (s[open + 1..i].iter().collect(), i + 1);
            }
        }
        i += 1;
    }
    panic!("unbalanced {o}");
}

/// Splits at commas that are not inside `()`, `{}`, `[]` or `<>`.
fn top_level(s: &str) -> Vec<String> {
    let (mut parts, mut depth, mut cur) = (Vec::new(), 0i32, String::new());
    let mut prev = ' ';
    for c in s.chars() {
        match c {
            '(' | '{' | '[' | '<' => depth += 1,
            ')' | '}' | ']' => depth -= 1,
            '>' if prev != '-' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(std::mem::take(&mut cur));
                prev = c;
                continue;
            }
            _ => {}
        }
        cur.push(c);
        prev = c;
    }
    parts.push(cur);
    parts
        .into_iter()
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// The public surface as descriptors: `struct`, `enum`, `type`, `use`, the
/// `pub fn`s of `impl Stacker` and the heads of public trait impls.
fn surface(src: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let text: Vec<char> = strip(src).chars().collect();
    let (mut items, mut impls) = (BTreeSet::new(), BTreeSet::new());
    let mut i = 0;
    let mut skip_next = false;
    let word_at = |i: usize, w: &str| {
        text[i..].iter().take(w.len() + 1).collect::<String>() == format!("{w} ")
            || text[i..].iter().take(w.len()).collect::<String>() == w
                && text
                    .get(i + w.len())
                    .is_some_and(|c| !c.is_alphanumeric() && *c != '_')
    };
    while i < text.len() {
        if text[i] == '@' && word_at(i + 1, "testkit") {
            skip_next = true;
            i += 8;
            continue;
        }
        let at_start = i == 0 || !(text[i - 1].is_alphanumeric() || text[i - 1] == '_');
        if at_start && (word_at(i, "pub") || word_at(i, "impl")) {
            let head_end = (i..text.len())
                .find(|&j| matches!(text[j], '{' | ';' | '('))
                .unwrap_or(text.len());
            let head: String = text[i..head_end].iter().collect();
            let head = head.trim().to_owned();
            let is_impl = head.starts_with("impl");
            // `pub(crate)` and the like are not public.
            if head.starts_with("pub(") {
                i += 1;
                continue;
            }
            let after_head =
                if is_impl || head.starts_with("pub struct") || head.starts_with("pub enum") {
                    text.get(head_end).copied()
                } else {
                    None
                };
            let skipped = std::mem::take(&mut skip_next);
            if head.starts_with("pub struct") || head.starts_with("pub enum") {
                if after_head == Some('{') {
                    let (body, next) = balanced(&text, head_end);
                    if !skipped {
                        let is_enum = head.starts_with("pub enum");
                        let mut members: Vec<String> = top_level(&body)
                            .into_iter()
                            .filter_map(|m| {
                                if is_enum {
                                    Some(m)
                                } else {
                                    m.strip_prefix("pub ").map(str::to_owned)
                                }
                            })
                            .map(|m| norm(&m))
                            .collect();
                        members.sort();
                        items.insert(format!("{}{{{}}}", norm(&head), members.join(",")));
                    }
                    i = next;
                    continue;
                }
            } else if is_impl {
                if head_end < text.len() && text[head_end] == '{' {
                    let (body, next) = balanced(&text, head_end);
                    let nh = norm(&head);
                    if nh.contains("for") && !skipped {
                        impls.insert(nh);
                    } else if nh == "impl Stacker" && !skipped {
                        items.extend(public_fns(&body));
                    }
                    i = next;
                    continue;
                }
            } else if !skipped && (head.starts_with("pub type") || head.starts_with("pub use")) {
                let end = (i..text.len()).find(|&j| text[j] == ';').unwrap();
                let whole: String = text[i..end].iter().collect();
                items.insert(norm(&whole));
                i = end;
                continue;
            }
        }
        i += 1;
    }
    (items, impls)
}

/// `pub fn name(args) -> ret` of an impl body, without bodies.
fn public_fns(body: &str) -> BTreeSet<String> {
    let text: Vec<char> = body.chars().collect();
    let mut out = BTreeSet::new();
    let mut i = 0;
    while i + 7 < text.len() {
        let rest: String = text[i..i + 7].iter().collect();
        if rest == "pub fn " && (i == 0 || !text[i - 1].is_alphanumeric()) {
            let open = (i..text.len()).find(|&j| text[j] == '(').unwrap();
            let (_, after_args) = balanced(&text, open);
            let end = (after_args..text.len())
                .find(|&j| text[j] == '{' || text[j] == ';')
                .unwrap();
            let sig: String = text[i..end].iter().collect();
            out.insert(format!("Stacker::{}", norm(&sig)));
            i = if text[end] == '{' {
                balanced(&text, end).1
            } else {
                end
            };
        } else {
            i += 1;
        }
    }
    out
}

fn api_source() -> String {
    format!("{}\n{}", read("src/api/mod.rs"), read("src/api/view.rs"))
}

#[test]
fn api_surface_matches_design() {
    // The specs live only in the maintainer's checkout (`.specs/` is not tracked).
    let spec = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.specs/features/ui-design-system/design.md");
    if !spec.exists() {
        eprintln!("skipped: {} is not in this checkout", spec.display());
        return;
    }
    let (design, _) = surface(&design_code());
    let (source, _) = surface(&api_source());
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
            source.iter().any(|d| d.starts_with(needle)),
            "the api surface lacks {needle}"
        );
    }
    let missing: Vec<_> = design.difference(&source).collect();
    let extra: Vec<_> = source.difference(&design).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "design.md has but the api lacks:\n{missing:#?}\nthe api has but design.md lacks:\n{extra:#?}"
    );
}

/// API AC 2: no type of a worker module appears in a public signature of
/// the facade, in a field of its view-data or in a public trait impl.
#[test]
fn api_surface_names_no_worker_type() {
    let (items, impls) = surface(&api_source());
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
    let raw = strip(&api_source());
    for descriptor in items.iter().chain(impls.iter()) {
        let words: Vec<&str> = descriptor
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .filter(|w| !w.is_empty())
            .collect();
        for t in forbidden_types {
            assert!(
                !words.contains(&t),
                "worker type {t} in a public item: {descriptor}"
            );
        }
    }
    for line in raw.lines().filter(|l| {
        let l = l.trim_start();
        l.starts_with("pub use") || l.starts_with("pub fn") || l.starts_with("pub type")
    }) {
        for m in forbidden_paths {
            assert!(
                !line.contains(&format!("{m}::")),
                "worker module {m} in a public line: {line}"
            );
        }
    }
    // The view-data file never names a worker module, in a `use` or a field.
    for line in strip(&read("src/api/view.rs")).lines() {
        for m in forbidden_paths {
            assert!(
                !line.contains(&format!("{m}::")),
                "view.rs names a worker module: {line}"
            );
        }
    }
}
