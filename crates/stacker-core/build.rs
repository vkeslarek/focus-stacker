//! Generates the LibRaw and libvips bindings with bindgen and sets the link flags.

use std::env;
use std::path::PathBuf;

/// The target platform of the build, as bindgen's clang sees it.
struct PlatformArguments;

impl PlatformArguments {
    /// Extra clang arguments of the Windows package build: bindgen runs on the
    /// Linux host, so it must parse the MSYS2 headers for the Windows target.
    /// Empty in dev mode and for Linux (PKG-15).
    fn windows_clang() -> Vec<String> {
        println!("cargo:rerun-if-env-changed=FOCUS_STACKER_PACKAGE");
        let target = env::var("TARGET").unwrap_or_default();
        if env::var_os("FOCUS_STACKER_PACKAGE").is_none() || !target.contains("windows") {
            return Vec::new();
        }
        vec![
            "--target=x86_64-w64-windows-gnu".into(),
            "--sysroot=/usr/x86_64-w64-mingw32ucrt".into(),
        ]
    }
}

/// Generates the LibRaw and libvips bindings with bindgen into `OUT_DIR` and emits the link flags.
fn main() {
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());
    let platform_arguments = PlatformArguments::windows_clang();

    let libraw = pkg_config::Config::new()
        .atleast_version("0.21")
        .probe("libraw_r")
        .expect("libraw_r >= 0.21 not found via pkg-config; install libraw-dev");
    bindgen::Builder::default()
        .header("../../cpp/wrapper_libraw.h")
        .clang_args(&platform_arguments)
        .clang_args(
            libraw
                .include_paths
                .iter()
                .map(|path| format!("-I{}", path.display())),
        )
        .allowlist_function("libraw_.*")
        .allowlist_type("libraw_.*")
        .allowlist_var("LIBRAW_.*")
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("libraw bindgen failed")
        .write_to_file(out_path.join("libraw_ffi.rs"))
        .expect("failed to write libraw bindings");

    let vips = pkg_config::Config::new()
        .atleast_version("8.6")
        .probe("vips")
        .expect("libvips >= 8.6 not found via pkg-config; install libvips-dev");
    bindgen::Builder::default()
        .header("../../cpp/wrapper_vips.h")
        .clang_args(&platform_arguments)
        .clang_args(
            vips.include_paths
                .iter()
                .map(|path| format!("-I{}", path.display())),
        )
        .allowlist_function(
            "(vips_.*|g_free|g_strfreev|g_object_ref|g_object_unref|g_object_get_property\
             |g_object_set_property|g_value_init|g_value_unset|g_value_dup_object\
             |g_value_set_object|g_value_set_double|g_value_set_int|g_value_set_string\
             |g_value_set_boolean|g_value_set_boxed|g_value_get_int|g_value_get_double|g_value_get_string\
             |g_value_get_boolean)",
        )
        .allowlist_type("(Vips.*|GValue|GObject|GType)")
        .allowlist_var("VIPS_.*")
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .generate()
        .expect("vips bindgen failed")
        .write_to_file(out_path.join("vips_ffi.rs"))
        .expect("failed to write vips bindings");
}
