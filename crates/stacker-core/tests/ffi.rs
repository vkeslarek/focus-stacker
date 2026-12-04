use stacker_core::ffi::libraw;

#[test]
fn libraw_runtime_version_matches_headers() {
    let runtime = libraw::version();
    assert!(!runtime.is_empty());
    assert_eq!(runtime, libraw::header_version());
}
