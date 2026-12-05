#![allow(clippy::disallowed_methods, reason = "build scripts are exempt")]

// PATCH (focus-stacker AD-021): shaders are compiled at run time from the embedded HLSL source,
// so nothing is precompiled here and no fxc.exe is needed.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}
