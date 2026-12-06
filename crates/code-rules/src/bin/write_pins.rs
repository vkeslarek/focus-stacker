//! Regenerates the test pins of some crates from the sources of another checkout.
//!
//! Usage: `write_pins <source root> <destination root> <crate>...`. For each crate, the test
//! names, assertions and constants found under `<source root>/crates/<crate>` are written into
//! `<destination root>/crates/<crate>/code-rules/`. Use it when the extractor gets stronger:
//! run the new extractor on the baseline sources, and the pins of the current tree must hold.

#![deny(missing_docs)]

use std::path::PathBuf;
use std::process::ExitCode;

use code_rules::rules::TestPins;
use code_rules::workspace::Workspace;

/// The command line of the pin writer.
struct PinWriter {
    source: Workspace,
    destination: PathBuf,
    crates: Vec<String>,
}

impl PinWriter {
    /// Reads the command line: source root, destination root, then one or more crate names.
    fn from_arguments(arguments: Vec<String>) -> Result<PinWriter, String> {
        if arguments.len() < 3 {
            return Err(
                "usage: write_pins <source root> <destination root> <crate>...".to_string(),
            );
        }
        Ok(PinWriter {
            source: Workspace::at(PathBuf::from(&arguments[0])),
            destination: PathBuf::from(&arguments[1]),
            crates: arguments[2..].to_vec(),
        })
    }

    /// Writes the pin files of every crate.
    fn write(&self) -> Result<(), String> {
        for name in &self.crates {
            let pins = TestPins::of(&self.source, name)?;
            let crate_root = self.destination.join("crates").join(name);
            pins.write_pin_files(&crate_root)?;
        }
        Ok(())
    }
}

/// Runs the pin writer on the command line and reports a failure on the error stream.
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match PinWriter::from_arguments(arguments).and_then(|writer| writer.write()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
