//! Stacks one real group twice, with the FGS and with the guided depth
//! regulariser, and writes both TIFFs for a visual comparison (design
//! question Q7).
//!
//! ```text
//! cargo run --release -p stacker-core --features real-data --example ab_regulariser \
//!     <dir> <group-name> <out-dir>
//! ```
//!
//! `<dir>` holds the CR3 files and `groups.json` (e.g. `image_tests`),
//! `<group-name>` is a name from `groups.json` (e.g. `IMG3`). The TIFFs land
//! in `<out-dir>/fgs/stacked/` and `<out-dir>/guided/stacked/`; an `<out-dir>`
//! inside `image_tests/` is refused.

use stacker_core::fusion::depth_map::fgs::FgsRegulariser;
use stacker_core::fusion::depth_map::guided::GuidedRegulariser;
use stacker_core::fusion::depth_map::regularise::DepthRegulariser;
use stacker_core::fusion::depth_map::{DepthMap, DepthMapParameters};
use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::jobs::CancelToken;
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::{GroupEvent, GroupJob, GroupPipeline};
use stacker_core::stack::settings::StackSettings;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The `groups.json` file of a folder of real photos.
struct GroupsFile;

impl GroupsFile {
    /// The files of the group called `name` in `groups.json`, in file-name order.
    /// The file has a fixed shape, so it is read by scanning for `"name"` keys
    /// and quoted `.CR3` strings.
    fn group_files(directory: &Path, name: &str) -> Result<Vec<String>, String> {
        let text = std::fs::read_to_string(directory.join("groups.json"))
            .map_err(|error| format!("cannot read {}/groups.json: {error}", directory.display()))?;
        let mut names = Vec::new();
        for chunk in text.split("\"name\"").skip(1) {
            let strings: Vec<&str> = chunk.split('"').skip(1).step_by(2).collect();
            names.push(strings[0].to_owned());
            if strings[0] == name {
                let mut files: Vec<String> = strings
                    .iter()
                    .filter(|candidate| candidate.ends_with(".CR3"))
                    .map(|candidate| (*candidate).to_owned())
                    .collect();
                files.sort();
                return Ok(files);
            }
        }
        Err(format!(
            "no group `{name}` in groups.json; it has {names:?}"
        ))
    }
}

/// The comparison run: the same group fused with each regulariser.
struct Comparison;

impl Comparison {
    /// The canonical input and output folders; an output folder inside `image_tests/` is refused.
    fn folders(directory: &str, output: &str) -> Result<(PathBuf, PathBuf), String> {
        let directory = PathBuf::from(directory)
            .canonicalize()
            .map_err(|error| format!("{directory}: {error}"))?;
        std::fs::create_dir_all(output).map_err(|error| format!("{output}: {error}"))?;
        let output = PathBuf::from(output)
            .canonicalize()
            .map_err(|error| format!("{output}: {error}"))?;
        let inside_image_tests = output
            .components()
            .any(|component| component.as_os_str() == "image_tests")
            || output.starts_with(&directory);
        if inside_image_tests {
            return Err(format!(
                "refusing to write into image_tests/: {}",
                output.display()
            ));
        }
        Ok((directory, output))
    }

    /// Reads the command line, stacks the group with each regulariser and prints the results.
    fn run() -> Result<(), String> {
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let [directory, name, output] = arguments.as_slice() else {
            return Err("usage: ab_regulariser <dir> <group-name> <out-dir>".to_owned());
        };
        let (directory, output) = Self::folders(directory, output)?;
        let files = GroupsFile::group_files(&directory, name)?;
        let frames: Vec<Arc<dyn FrameSource>> = files
            .iter()
            .map(|file| Arc::new(FileSource::new(directory.join(file))) as Arc<dyn FrameSource>)
            .collect();
        println!("{name}: {} frames", frames.len());

        let settings = StackSettings::default();
        let parameters = DepthMapParameters {
            smoothing_radius: settings.depth_map.smoothing_radius as f32,
            transition_width: settings.depth_map.transition_width,
        };
        let regularisers: [(&str, Box<dyn DepthRegulariser>); 2] = [
            ("fgs", Box::new(FgsRegulariser::default())),
            ("guided", Box::new(GuidedRegulariser::default())),
        ];
        for (label, regulariser) in regularisers {
            let job = GroupJob {
                group: GroupId(1),
                name: name.clone(),
                dir: output.join(label),
                frames: frames.clone(),
            };
            let method = DepthMap::new(parameters, regulariser);
            let started = Instant::now();
            let log = |event: GroupEvent| {
                if let GroupEvent::FrameDropped { name, reason } = event {
                    eprintln!("  left out {name}: {reason}");
                }
            };
            let path =
                GroupPipeline::process_with(&job, &settings, &method, &log, &CancelToken::new())
                    .map_err(|error| format!("{label}: {error}"))?;
            println!(
                "{label}: {} ({} s)",
                path.display(),
                started.elapsed().as_secs()
            );
        }
        Ok(())
    }
}

/// Runs the comparison and exits with status 1 and the message when it fails.
fn main() {
    if let Err(message) = Comparison::run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
