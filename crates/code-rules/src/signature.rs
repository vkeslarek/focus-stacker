//! The signature of an assertion: what a test pins, without the names it calls.

use proc_macro2::{Spacing, TokenStream, TokenTree};

/// What the token before a run of punctuation was.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    /// Nothing, an operator or a keyword: the next token starts an operand.
    Start,
    /// A name that is not a keyword, including `true` and `false`.
    Name,
    /// A literal or a closed group: an operand, but not a name.
    Operand,
}

/// Builds the signature of one assertion call, written as a macro or as a call to a helper.
///
/// A signature is `<name>|<operators>|<literals>`, with the operators and the literals in the
/// order they are written.
/// - The operators are the comparisons (`==`, `!=`, `<`, `>`, `<=`, `>=`), the logic (`&&`, `||`)
///   and a prefix `!`. The bang of a macro call (`matches!`) is not one.
/// - The literals are the numbers (with their minus sign), the strings and characters verbatim,
///   and `true` and `false`.
///
/// Renaming a function or a variable inside the assertion leaves it unchanged; deleting the
/// assertion or changing a literal, a message or an operator changes it.
pub struct AssertionSignature {
    operators: Vec<String>,
    literals: Vec<String>,
    run: String,
    minus_pending: bool,
    before: Before,
    before_run: Before,
}

impl AssertionSignature {
    /// Words that end an expression instead of being an operand, so `if !ready` has a prefix `!`.
    const KEYWORDS: [&'static str; 10] = [
        "if", "else", "match", "return", "in", "while", "move", "let", "break", "as",
    ];

    /// The signature of the assertion called `name` with the argument `tokens`.
    pub fn of(name: &str, tokens: TokenStream) -> String {
        let mut signature = AssertionSignature {
            operators: Vec::new(),
            literals: Vec::new(),
            run: String::new(),
            minus_pending: false,
            before: Before::Start,
            before_run: Before::Start,
        };
        signature.scan(tokens);
        signature.end_run();
        format!(
            "{name}|{}|{}",
            signature.operators.join(" "),
            signature.literals.join(" ")
        )
    }

    /// `text` on one line, so it can be one line of a pin file.
    pub fn single_line(text: &str) -> String {
        text.replace('\n', "\\n").replace('\r', "\\r")
    }

    /// Reads `tokens`, and the groups inside them, in order.
    fn scan(&mut self, tokens: TokenStream) {
        for tree in tokens {
            match tree {
                TokenTree::Punct(punctuation) => {
                    if self.run.is_empty() {
                        self.before_run = self.before;
                    }
                    self.run.push(punctuation.as_char());
                    if punctuation.spacing() == Spacing::Alone {
                        self.end_run();
                    }
                }
                TokenTree::Group(group) => {
                    self.end_run();
                    self.minus_pending = false;
                    self.scan(group.stream());
                    self.end_run();
                    self.before = Before::Operand;
                }
                TokenTree::Literal(literal) => {
                    self.end_run();
                    self.take_literal(&literal.to_string());
                    self.before = Before::Operand;
                }
                TokenTree::Ident(identifier) => {
                    self.end_run();
                    self.minus_pending = false;
                    self.take_identifier(&identifier.to_string());
                }
            }
        }
    }

    /// Closes a run of punctuation: it is operators, a minus sign, or noise.
    fn end_run(&mut self) {
        let run = std::mem::take(&mut self.run);
        if run.is_empty() {
            return;
        }
        let bangs = run
            .chars()
            .rev()
            .take_while(|&character| character == '!')
            .count();
        let body = &run[..run.len() - bangs];
        let body_taken = self.take_body(body);
        if !body_taken && !body.is_empty() {
            self.minus_pending = run == "-";
        }
        let follows_name = body.is_empty() && self.before_run == Before::Name;
        if !follows_name {
            for _ in 0..bangs {
                self.operators.push("!".to_string());
            }
        }
        self.before = Before::Start;
    }

    /// Keeps `body` when it is a comparison, or a logical operator after an operand. Returns
    /// whether it was one.
    fn take_body(&mut self, body: &str) -> bool {
        let comparison = matches!(body, "==" | "!=" | "<=" | ">=" | "<" | ">");
        let logic = matches!(body, "&&" | "||") && self.before_run != Before::Start;
        if comparison || logic {
            self.operators.push(body.to_string());
            self.minus_pending = false;
        }
        comparison || logic
    }

    /// Keeps `text` when it is not a name: a number with its minus sign, a string or a character.
    fn take_literal(&mut self, text: &str) {
        if text.starts_with(|character: char| character.is_ascii_digit()) {
            let sign = if self.minus_pending { "-" } else { "" };
            self.literals.push(format!("{sign}{text}"));
        } else {
            self.literals.push(Self::single_line(text));
        }
        self.minus_pending = false;
    }

    /// Keeps `true` and `false`; any other name only moves the state of the scan.
    fn take_identifier(&mut self, text: &str) {
        if text == "true" || text == "false" {
            self.literals.push(text.to_string());
        }
        self.before = if Self::KEYWORDS.contains(&text) {
            Before::Start
        } else {
            Before::Name
        };
    }
}
