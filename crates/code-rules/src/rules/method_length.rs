//! Rule `method_length`: a function is at most 60 lines, a test function at most 100.

use crate::file::RustFile;
use crate::rule::{Finding, Rule};

/// The longest a function may be, in lines from the `fn` line to the closing brace.
pub const MAXIMUM_LINES: usize = 60;

/// The longest a function under a test attribute may be.
pub const MAXIMUM_TEST_LINES: usize = 100;

/// A finding is a function longer than its limit.
pub struct MethodLength;

impl Rule for MethodLength {
    fn name(&self) -> &str {
        "method_length"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .functions
            .iter()
            .filter(|function| {
                let limit = if function.test_attribute {
                    MAXIMUM_TEST_LINES
                } else {
                    MAXIMUM_LINES
                };
                function.has_body && function.length() > limit
            })
            .map(|function| {
                Finding::new(
                    file,
                    function.path.clone(),
                    format!(
                        "{} lines; split it into one method per step (limit {})",
                        function.length(),
                        if function.test_attribute {
                            MAXIMUM_TEST_LINES
                        } else {
                            MAXIMUM_LINES
                        }
                    ),
                )
            })
            .collect()
    }
}
