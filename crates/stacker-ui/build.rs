//! Embeds the third-party notices: `notices.py` names the file in
//! `FOCUS_STACKER_NOTICES`; without it a dev placeholder is embedded.

use std::{env, fs, path::PathBuf};

/// Writes the third-party notices text into `OUT_DIR/notices.txt` for the binary to embed.
fn main() {
    println!("cargo:rerun-if-env-changed=FOCUS_STACKER_NOTICES");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("notices.txt");
    let text = match env::var_os("FOCUS_STACKER_NOTICES") {
        Some(path) => {
            println!("cargo:rerun-if-changed={}", PathBuf::from(&path).display());
            fs::read_to_string(&path).expect("FOCUS_STACKER_NOTICES must name a readable file")
        }
        None => "Third-party notices are embedded in package builds (FOCUS_STACKER_NOTICES); \
                 this is a development build.\n"
            .to_owned(),
    };
    fs::write(out, text).unwrap();
}
