//! The allowance files and the comparison of their lines with the findings of a rule.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::rule::Finding;

/// One line of an allowance file: `<file> <item>`, optionally followed by `# <reason>`.
///
/// A line without a reason, or whose reason starts with `debt`, is open debt that a later task
/// closes. Any other reason makes the line a permanent exception.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The line number in the file, starting at 1.
    pub number: usize,
    /// The file the finding is in.
    pub file: String,
    /// The owner path of the item.
    pub item: String,
    /// The reason, when the line has one.
    pub reason: Option<String>,
}

impl Line {
    /// The text that a finding must produce to match this line: `<file> <item>`.
    pub fn key(&self) -> String {
        format!("{} {}", self.file, self.item)
    }

    /// Whether the line is open debt rather than a permanent exception.
    pub fn is_open_debt(&self) -> bool {
        match &self.reason {
            None => true,
            Some(reason) => reason.to_ascii_lowercase().starts_with("debt"),
        }
    }

    /// The text of the line as it stands in an allowance file.
    fn render(&self) -> String {
        match &self.reason {
            Some(reason) => format!("{} {}  # {}", self.file, self.item, reason),
            None => self.key(),
        }
    }
}

/// An allowance file that is missing, unreadable or malformed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AllowanceFailure {
    /// The file does not exist.
    Missing {
        /// Where the guard looked.
        path: String,
    },
    /// The file exists but could not be read.
    Unreadable {
        /// The file.
        path: String,
        /// The operating system's message.
        message: String,
    },
    /// A line is not `<file> <item>` with an optional `# <reason>`.
    Malformed {
        /// The file.
        path: String,
        /// The line number, starting at 1.
        number: usize,
        /// The text of the line.
        text: String,
    },
}

impl fmt::Display for AllowanceFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AllowanceFailure::Missing { path } => write!(
                formatter,
                "allowance file {path} is missing; create it (an empty file means no allowed findings)"
            ),
            AllowanceFailure::Unreadable { path, message } => {
                write!(formatter, "allowance file {path} cannot be read: {message}")
            }
            AllowanceFailure::Malformed { path, number, text } => write!(
                formatter,
                "allowance file {path} line {number} is malformed: `{text}`; a line is `<file> <item>` with an optional `# <reason>`"
            ),
        }
    }
}

impl std::error::Error for AllowanceFailure {}

/// The result of comparing findings with an allowance file.
#[derive(Debug)]
pub struct Verdict {
    /// Findings that no line allows.
    pub unlisted: Vec<Finding>,
    /// Lines that no finding matches any more.
    pub stale: Vec<Line>,
}

impl Verdict {
    /// Whether the findings and the lines are the same set.
    pub fn is_clean(&self) -> bool {
        self.unlisted.is_empty() && self.stale.is_empty()
    }

    /// The text of a failing guard: each finding with its file, item and rule, then each stale
    /// line, with what to do about it.
    pub fn report(&self, rule: &str, allowance_path: &str) -> String {
        let mut text = String::new();
        if !self.unlisted.is_empty() {
            text.push_str(&format!(
                "{rule}: {} finding(s) are not in {allowance_path}. Fix the code; a violation is never added to the allowance file:\n",
                self.unlisted.len()
            ));
            for finding in &self.unlisted {
                text.push_str(&format!(
                    "  {rule}: {} {} - {}\n",
                    finding.file, finding.item, finding.detail
                ));
            }
        }
        if !self.stale.is_empty() {
            text.push_str(&format!(
                "{rule}: {} line(s) of {allowance_path} match no finding. Delete them:\n",
                self.stale.len()
            ));
            for line in &self.stale {
                text.push_str(&format!("  line {}: {}\n", line.number, line.key()));
            }
        }
        text
    }
}

/// The parsed allowance file of one rule for one crate.
#[derive(Clone, Debug)]
pub struct Allowance {
    path: String,
    lines: Vec<Line>,
}

impl Allowance {
    /// The place of the allowance file of `rule` for the crate at `crate_root`.
    pub fn path_of(crate_root: &Path, rule: &str) -> PathBuf {
        crate_root.join("code-rules").join(format!("{rule}.allow"))
    }

    /// Reads the allowance file of `rule` for the crate at `crate_root`.
    pub fn read(crate_root: &Path, rule: &str) -> Result<Allowance, AllowanceFailure> {
        let path = Self::path_of(crate_root, rule);
        let label = path.display().to_string();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(AllowanceFailure::Missing { path: label });
            }
            Err(error) => {
                return Err(AllowanceFailure::Unreadable {
                    path: label,
                    message: error.to_string(),
                });
            }
        };
        Self::parse(&label, &text)
    }

    /// Parses the text of an allowance file; `label` names it in failures.
    pub fn parse(label: &str, text: &str) -> Result<Allowance, AllowanceFailure> {
        let mut lines = Vec::new();
        for (index, raw) in text.lines().enumerate() {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let (body, reason) = match trimmed.split_once('#') {
                Some((body, reason)) => (body.trim(), Some(reason.trim().to_string())),
                None => (trimmed, None),
            };
            let words: Vec<&str> = body.split_whitespace().collect();
            let malformed = words.len() != 2 || reason.as_deref() == Some("");
            if malformed {
                return Err(AllowanceFailure::Malformed {
                    path: label.to_string(),
                    number: index + 1,
                    text: raw.to_string(),
                });
            }
            lines.push(Line {
                number: index + 1,
                file: words[0].to_string(),
                item: words[1].to_string(),
                reason,
            });
        }
        Ok(Allowance {
            path: label.to_string(),
            lines,
        })
    }

    /// An allowance with no lines, for the file at `path`.
    pub fn empty(path: &Path) -> Allowance {
        Allowance {
            path: path.display().to_string(),
            lines: Vec::new(),
        }
    }

    /// The name of the file, for messages.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Every line.
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The lines that are open debt.
    pub fn open_debt(&self) -> Vec<&Line> {
        self.lines
            .iter()
            .filter(|line| line.is_open_debt())
            .collect()
    }

    /// Compares the findings with the lines as multisets: a finding that occurs twice needs two
    /// lines.
    pub fn compare(&self, findings: &[Finding]) -> Verdict {
        let mut pending: BTreeMap<String, Vec<&Finding>> = BTreeMap::new();
        for finding in findings {
            pending.entry(finding.key()).or_default().push(finding);
        }
        let mut stale = Vec::new();
        for line in &self.lines {
            let matched = pending.get_mut(&line.key()).and_then(Vec::pop);
            if matched.is_none() {
                stale.push(line.clone());
            }
        }
        let mut unlisted: Vec<Finding> = pending.into_values().flatten().cloned().collect();
        unlisted.sort_by_key(Finding::key);
        Verdict { unlisted, stale }
    }

    /// The text of an allowance file for `findings`, sorted, keeping the reasons the lines of
    /// `self` already carry and giving a fresh line the reason `starting_reason` returns.
    pub fn render(
        &self,
        rule: &str,
        crate_name: &str,
        findings: &[Finding],
        starting_reason: &dyn Fn(&Finding) -> Option<String>,
    ) -> String {
        let mut kept: BTreeMap<String, Vec<Option<String>>> = BTreeMap::new();
        for line in &self.lines {
            kept.entry(line.key())
                .or_default()
                .push(line.reason.clone());
        }
        let mut rendered: Vec<Line> = Vec::new();
        for finding in findings {
            let reason = match kept.get_mut(&finding.key()).and_then(Vec::pop) {
                Some(reason) => reason,
                None => starting_reason(finding),
            };
            rendered.push(Line {
                number: 0,
                file: finding.file.clone(),
                item: finding.item.clone(),
                reason,
            });
        }
        rendered.sort_by_key(Line::render);
        let mut text = format!("# {rule} - {crate_name}\n");
        for line in rendered {
            text.push_str(&line.render());
            text.push('\n');
        }
        text
    }
}
