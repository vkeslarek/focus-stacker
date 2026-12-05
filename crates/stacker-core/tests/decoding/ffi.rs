//! The bindings tests: the LibRaw and libvips versions, calls by name and error text.

use stacker_core::ffi::libraw::LibRaw;

/// The LibRaw library loaded at run time reports the same version as the headers the bindings were generated from.
#[test]
fn libraw_runtime_version_matches_headers() {
    let runtime = LibRaw::version();
    assert!(!runtime.is_empty());
    assert_eq!(runtime, LibRaw::header_version());
}

use stacker_core::Error;
use stacker_core::ffi::vips::{Arg, Vips, VipsOperation};

/// Initialising libvips twice is harmless, and an operation called by name returns the image it builds with the requested size and bands.
#[test]
fn vips_call_by_name_creates_image() {
    Vips::init().expect("first init");
    Vips::init().expect("init is idempotent");
    let out = VipsOperation::call(
        "black",
        &[
            ("width", Arg::Int(7)),
            ("height", Arg::Int(5)),
            ("bands", Arg::Int(3)),
        ],
    )
    .expect("black must run");
    let image = out.image("out").expect("black has an `out` image");
    assert_eq!((image.width(), image.height(), image.bands()), (7, 5, 3));
}

/// A libvips operation that fails, or that does not exist, returns `Error::Vips` with the library's own message instead of panicking.
#[test]
fn vips_error_text_is_returned() {
    // A real operation whose build fails: the input file does not exist.
    let failure = VipsOperation::call(
        "pngload",
        &[(
            "filename",
            Arg::Str("/nonexistent/focus-stacker/missing.png"),
        )],
    );
    match failure {
        Err(Error::Vips(message)) => assert!(!message.is_empty()),
        other => panic!("expected Error::Vips, got ok={}", other.is_ok()),
    }
    // An operation that does not exist.
    match VipsOperation::call("no_such_operation", &[]) {
        Err(Error::Vips(message)) => assert!(!message.is_empty()),
        other => panic!("expected Error::Vips, got ok={}", other.is_ok()),
    }
}
