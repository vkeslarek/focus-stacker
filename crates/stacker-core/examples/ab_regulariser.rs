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

use stacker_core::fusion::dmap::fgs::FgsRegulariser;
use stacker_core::fusion::dmap::guided::GuidedRegulariser;
use stacker_core::fusion::dmap::regularise::DepthRegulariser;
use stacker_core::fusion::dmap::{DepthMap, DepthMapParams};
use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::jobs::CancelToken;
use stacker_core::library::GroupId;
use stacker_core::stack::pipeline::{GroupEvent, GroupJob, process_group_with};
use stacker_core::stack::settings::StackSettings;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The files of the group called `name` in `groups.json`, in file-name order.
/// The file has a fixed shape, so it is read by scanning for `"name"` keys
/// and quoted `.CR3` strings.
fn group_files(dir: &Path, name: &str) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(dir.join("groups.json"))
        .map_err(|e| format!("cannot read {}/groups.json: {e}", dir.display()))?;
    let mut names = Vec::new();
    for chunk in text.split("\"name\"").skip(1) {
        let strings: Vec<&str> = chunk.split('"').skip(1).step_by(2).collect();
        names.push(strings[0].to_owned());
        if strings[0] == name {
            let mut files: Vec<String> = strings
                .iter()
                .filter(|s| s.ends_with(".CR3"))
                .map(|s| (*s).to_owned())
                .collect();
            files.sort();
            return Ok(files);
        }
    }
    Err(format!(
        "no group `{name}` in groups.json; it has {names:?}"
    ))
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, name, out] = args.as_slice() else {
        return Err("usage: ab_regulariser <dir> <group-name> <out-dir>".to_owned());
    };
    let dir = PathBuf::from(dir)
        .canonicalize()
        .map_err(|e| format!("{dir}: {e}"))?;
    std::fs::create_dir_all(out).map_err(|e| format!("{out}: {e}"))?;
    let out = PathBuf::from(out)
        .canonicalize()
        .map_err(|e| format!("{out}: {e}"))?;
    let inside_image_tests =
        out.components().any(|c| c.as_os_str() == "image_tests") || out.starts_with(&dir);
    if inside_image_tests {
        return Err(format!(
            "refusing to write into image_tests/: {}",
            out.display()
        ));
    }
    let files = group_files(&dir, name)?;
    let frames: Vec<Arc<dyn FrameSource>> = files
        .iter()
        .map(|f| Arc::new(FileSource::new(dir.join(f))) as Arc<dyn FrameSource>)
        .collect();
    println!("{name}: {} frames", frames.len());

    let settings = StackSettings::default();
    let params = DepthMapParams {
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
            dir: out.join(label),
            frames: frames.clone(),
        };
        let method = DepthMap::new(params, regulariser);
        let started = Instant::now();
        let report = |e: GroupEvent| {
            if let GroupEvent::FrameDropped { name, reason } = e {
                eprintln!("  left out {name}: {reason}");
            }
        };
        let path = process_group_with(&job, &settings, &method, &report, &CancelToken::new())
            .map_err(|e| format!("{label}: {e}"))?;
        println!(
            "{label}: {} ({} s)",
            path.display(),
            started.elapsed().as_secs()
        );
    }
    Ok(())
}

fn main() {
    if let Err(message) = run() {
        eprintln!("{message}");
        std::process::exit(1);
    }
}
