//! Library model tests: listing, group editing, selection, locks.

use stacker_core::image::{Rgb16, Rgba8};
use stacker_core::library::{Library, scan_dir};
use stacker_core::testkit::files;
use std::path::{Path, PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tiny() -> Rgb16 {
    Rgb16::new(4, 4, vec![1000; 48]).unwrap()
}

/// Writes a raster file with the given modification time (the capture time
/// of a file without EXIF).
fn raster(dir: &Path, name: &str, mtime: i64) -> PathBuf {
    let path = dir.join(name);
    files::write_image(&path, &tiny()).unwrap();
    files::set_mtime(&path, mtime).unwrap();
    path
}

fn names(lib: &Library) -> Vec<String> {
    lib.items().iter().map(|i| i.file_name.clone()).collect()
}

#[test]
fn listing_filters_supported_extensions_and_sorts_by_capture_time() {
    let dir = temp_dir("lib_listing");
    // File names sort differently from capture times on purpose.
    raster(&dir, "a_late.jpg", 3_000_000);
    raster(&dir, "C_UPPER.TIF", 1_000_000);
    raster(&dir, "b_mid.png", 2_000_000);
    let corrupt = dir.join("broken.cr3");
    files::corrupt_file(&corrupt).unwrap();
    files::set_mtime(&corrupt, 2_500_000).unwrap();
    std::fs::write(dir.join("notes.txt"), "x").unwrap();
    std::fs::create_dir(dir.join("sub")).unwrap();

    let lib = Library::open(scan_dir(&dir).unwrap());
    assert_eq!(
        names(&lib),
        ["C_UPPER.TIF", "b_mid.png", "broken.cr3", "a_late.jpg"]
    );
    assert!(lib.items().iter().all(|i| i.group.is_none()));
    assert!(lib.groups().is_empty());
    assert_eq!(lib.subdirs(), ["sub"]);
    assert_eq!(lib.ungrouped().len(), 4);
}

#[test]
fn empty_directory_reports_no_images_message() {
    let only_txt = temp_dir("lib_empty");
    std::fs::write(only_txt.join("notes.txt"), "x").unwrap();
    let lib = Library::open(scan_dir(&only_txt).unwrap());
    assert_eq!(lib.empty_message(), Some("No images in this folder"));

    let with_image = temp_dir("lib_not_empty");
    raster(&with_image, "a.jpg", 1_000_000);
    let lib = Library::open(scan_dir(&with_image).unwrap());
    assert_eq!(lib.empty_message(), None);
}

#[test]
fn undecodable_file_keeps_error_state_with_message() {
    use stacker_core::library::ItemState;
    let dir = temp_dir("lib_error");
    raster(&dir, "ok.jpg", 1_000_000);
    files::corrupt_file(&dir.join("bad.cr3")).unwrap();
    let mut lib = Library::open(scan_dir(&dir).unwrap());
    let bad = lib
        .items()
        .iter()
        .find(|i| i.file_name == "bad.cr3")
        .unwrap();
    match &bad.state {
        ItemState::Error(msg) => assert!(!msg.is_empty()),
        other => panic!("expected the error state, got {other:?}"),
    }
    // A thumbnail failure later has the same outcome and keeps the message.
    let ok = lib
        .items()
        .iter()
        .find(|i| i.file_name == "ok.jpg")
        .unwrap()
        .id;
    assert!(matches!(
        lib.items()[ok.0 as usize].state,
        ItemState::Pending
    ));
    lib.set_thumb(ok, Ok(Rgba8::new(1, 1, vec![0; 4]).unwrap()));
    assert!(matches!(
        lib.items()[ok.0 as usize].state,
        ItemState::Ready(_)
    ));
    lib.set_thumb(ok, Err("decoder said no".into()));
    match &lib.items()[ok.0 as usize].state {
        ItemState::Error(msg) => assert_eq!(msg, "decoder said no"),
        other => panic!("expected the error state, got {other:?}"),
    }
}
