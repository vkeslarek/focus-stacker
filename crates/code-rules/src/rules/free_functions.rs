//! Rule `free_functions`: every function is a method of the type that owns its data.

use crate::facts::FunctionParent;
use crate::file::RustFile;
use crate::rule::{Finding, Rule};

/// A finding is a function whose parent is not an `impl` or a trait. Functions under a test
/// attribute are exempt as a class; `main` and `extern` declarations are listed one by one.
pub struct FreeFunctions;

impl Rule for FreeFunctions {
    fn name(&self) -> &str {
        "free_functions"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        file.facts()
            .functions
            .iter()
            .filter(|function| {
                matches!(
                    function.parent,
                    FunctionParent::Module | FunctionParent::Function | FunctionParent::Foreign
                ) && !function.test_attribute
            })
            .map(|function| {
                Finding::new(
                    file,
                    function.path.clone(),
                    "a free function; make it a method of the type that owns the data it reads",
                )
            })
            .collect()
    }

    fn starting_reason(&self, finding: &Finding) -> Option<String> {
        let name = finding.item.rsplit("::").next().unwrap_or("");
        let foreign = finding.item.contains("extern::");
        if foreign {
            Some("language: an extern declaration is a free function".to_string())
        } else if name == "main" && !finding.item.contains("::") {
            Some("language: a binary, example or build script starts at main".to_string())
        } else {
            None
        }
    }
}
