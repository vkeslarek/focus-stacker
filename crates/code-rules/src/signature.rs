//! The signature of an assertion: what a test pins, without the names it calls.

use proc_macro2::{Spacing, TokenStream, TokenTree};

/// Builds the signature of one assertion macro call.
///
/// A signature is `<macro>|<comparison operators>|<numeric literals>`, with the operators and
/// the literals in the order they are written. Renaming a function or a variable inside the
/// assertion leaves it unchanged; deleting the assertion or changing a literal or an operator
/// changes it.
pub struct AssertionSignature {
    operators: Vec<String>,
    literals: Vec<String>,
    run: String,
    minus_pending: bool,
}

impl AssertionSignature {
    /// The signature of the macro called `name` with the argument `tokens`.
    pub fn of(name: &str, tokens: TokenStream) -> String {
        let mut signature = AssertionSignature {
            operators: Vec::new(),
            literals: Vec::new(),
            run: String::new(),
            minus_pending: false,
        };
        signature.scan(tokens);
        signature.end_run();
        format!(
            "{name}|{}|{}",
            signature.operators.join(" "),
            signature.literals.join(" ")
        )
    }

    /// Reads `tokens`, and the groups inside them, in order.
    fn scan(&mut self, tokens: TokenStream) {
        for tree in tokens {
            match tree {
                TokenTree::Punct(punctuation) => {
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
                }
                TokenTree::Literal(literal) => {
                    self.end_run();
                    self.take_literal(&literal.to_string());
                }
                TokenTree::Ident(_) => {
                    self.end_run();
                    self.minus_pending = false;
                }
            }
        }
    }

    /// Closes a run of punctuation: it is a comparison operator, a minus sign, or noise.
    fn end_run(&mut self) {
        let run = std::mem::take(&mut self.run);
        if matches!(run.as_str(), "==" | "!=" | "<=" | ">=" | "<" | ">") {
            self.operators.push(run);
            self.minus_pending = false;
        } else {
            self.minus_pending = run == "-";
        }
    }

    /// Keeps `text` when it is a number, with its minus sign.
    fn take_literal(&mut self, text: &str) {
        if text.starts_with(|character: char| character.is_ascii_digit()) {
            let sign = if self.minus_pending { "-" } else { "" };
            self.literals.push(format!("{sign}{text}"));
        }
        self.minus_pending = false;
    }
}
