use stacker_core::ffi::libraw;

#[test]
fn libraw_runtime_version_matches_headers() {
    let runtime = libraw::version();
    assert!(!runtime.is_empty());
    assert_eq!(runtime, libraw::header_version());
}

use stacker_core::Error;
use stacker_core::ffi::vips::{self, Arg};

#[test]
fn vips_call_by_name_creates_image() {
    vips::init().expect("first init");
    vips::init().expect("init is idempotent");
    let out = vips::call(
        "black",
        &[
            ("width", Arg::Int(7)),
            ("height", Arg::Int(5)),
            ("bands", Arg::Int(3)),
        ],
    )
    .expect("black must run");
    let img = out.image("out").expect("black has an `out` image");
    assert_eq!((img.width(), img.height(), img.bands()), (7, 5, 3));
}

#[test]
fn vips_error_text_is_returned() {
    // A real operation whose build fails: the input file does not exist.
    let failure = vips::call(
        "pngload",
        &[(
            "filename",
            Arg::Str("/nonexistent/focus-stacker/missing.png"),
        )],
    );
    match failure {
        Err(Error::Vips(msg)) => assert!(!msg.is_empty()),
        other => panic!("expected Error::Vips, got ok={}", other.is_ok()),
    }
    // An operation that does not exist.
    match vips::call("no_such_operation", &[]) {
        Err(Error::Vips(msg)) => assert!(!msg.is_empty()),
        other => panic!("expected Error::Vips, got ok={}", other.is_ok()),
    }
}
