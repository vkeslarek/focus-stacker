//! The safety rules: `panics_in_production` and `unsafe_sites`.

use crate::file::RustFile;
use crate::rule::{Finding, Rule};

/// Rule `panics_in_production`: a finding is a `.unwrap()`, an `.expect(..)` or a `panic!` outside
/// test code. A build script is exempt (decision D9). An occurrence that input can reach becomes
/// an error value; one that guards an invariant keeps a reasoned line.
pub struct PanicsInProduction;

impl Rule for PanicsInProduction {
    fn name(&self) -> &str {
        "panics_in_production"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        if file.path() == "build.rs" {
            return Vec::new();
        }
        file.facts()
            .panics
            .iter()
            .filter(|site| !site.in_test_code)
            .map(|site| {
                Finding::of_site(
                    file,
                    site,
                    "return an error that names the input, or keep the line with the invariant as its reason",
                )
            })
            .collect()
    }
}

/// Rule `unsafe_sites`: a finding is an `unsafe` block, function, impl or trait, or an `extern`
/// block, outside the four files that may hold `unsafe`.
pub struct UnsafeSites;

impl UnsafeSites {
    /// The files that may hold `unsafe`, relative to their crate (design: Confining `unsafe`).
    pub const NAMED_FILES: [&'static str; 4] = [
        "src/ffi/libraw.rs",
        "src/ffi/vips.rs",
        "src/ffi/memory.rs",
        "src/console.rs",
    ];
}

impl Rule for UnsafeSites {
    fn name(&self) -> &str {
        "unsafe_sites"
    }

    fn findings(&self, file: &RustFile) -> Vec<Finding> {
        if Self::NAMED_FILES.contains(&file.path()) {
            return Vec::new();
        }
        file.facts()
            .unsafe_sites
            .iter()
            .map(|site| {
                Finding::of_site(
                    file,
                    site,
                    "move the site into a named FFI file and give it a safe owner",
                )
            })
            .collect()
    }
}
