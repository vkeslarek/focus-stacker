//! Library model tests: listing, group editing, selection, locks.

use stacker_core::image::{Rgb16, Rgba8};
use stacker_core::library::{EditError, EditOp, GroupId, ItemId, Library, SelectMode, scan_dir};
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

/// Six decodable files `f0.jpg` .. `f5.jpg` in capture order (ids 0..=5) and
/// one undecodable `bad.cr3` (id 6, the newest). Returns the library and its directory.
fn fixture(name: &str) -> (Library, PathBuf) {
    let dir = temp_dir(name);
    for k in 0..6 {
        raster(&dir, &format!("f{k}.jpg"), 1_000_000 + 1000 * k);
    }
    let bad = dir.join("bad.cr3");
    files::corrupt_file(&bad).unwrap();
    files::set_mtime(&bad, 2_000_000).unwrap();
    (Library::open(scan_dir(&dir).unwrap()), dir)
}

fn ids(v: &[u32]) -> Vec<ItemId> {
    v.iter().map(|&i| ItemId(i)).collect()
}

fn members(lib: &Library, g: GroupId) -> Vec<u32> {
    lib.groups()
        .iter()
        .find(|x| x.id == g)
        .unwrap_or_else(|| panic!("group {g:?} does not exist"))
        .members
        .iter()
        .map(|m| m.0)
        .collect()
}

/// Groups [0, 1, 4] and [2, 3]; item 5 stays ungrouped.
fn grouped(name: &str) -> (Library, GroupId, GroupId, PathBuf) {
    let (mut lib, dir) = fixture(name);
    lib.replace_groups(vec![ids(&[0, 1, 4]), ids(&[2, 3])]);
    let (a, b) = (lib.groups()[0].id, lib.groups()[1].id);
    (lib, a, b, dir)
}

#[test]
fn move_items_changes_group_and_orders_by_capture_time() {
    let (mut lib, a, b, _) = grouped("lib_move");
    // Item 0 comes from group A, item 5 was ungrouped; both are earlier or
    // later than the members of B, so the order must be recomputed.
    lib.apply(EditOp::MoveToGroup {
        items: ids(&[5, 0]),
        group: b,
    })
    .unwrap();
    assert_eq!(members(&lib, b), [0, 2, 3, 5]);
    assert_eq!(members(&lib, a), [1, 4]);
    assert_eq!(lib.items()[0].group, Some(b));
    assert_eq!(lib.items()[5].group, Some(b));
}

#[test]
fn removed_items_become_ungrouped() {
    let (mut lib, a, _, _) = grouped("lib_remove");
    lib.apply(EditOp::RemoveFromGroup {
        items: ids(&[1, 4]),
    })
    .unwrap();
    assert_eq!(members(&lib, a), [0]);
    assert_eq!(lib.ungrouped(), ids(&[1, 4, 5, 6]));
    assert!(lib.items()[1].group.is_none() && lib.items()[4].group.is_none());
}

#[test]
fn create_group_contains_exactly_selection() {
    let (mut lib, a, _, _) = grouped("lib_create");
    lib.apply(EditOp::CreateGroup {
        items: ids(&[5, 1]),
    })
    .unwrap();
    assert_eq!(lib.groups().len(), 3);
    let new = lib.groups().last().unwrap();
    assert_eq!(new.name, "Group 3");
    assert_eq!(new.members, ids(&[1, 5]));
    assert_eq!(members(&lib, a), [0, 4]);
    assert!(lib.apply(EditOp::CreateGroup { items: vec![] }).is_err());
}

#[test]
fn delete_group_ungroups_members_and_keeps_files() {
    let (mut lib, a, b, dir) = grouped("lib_delete");
    lib.apply(EditOp::DeleteGroup { group: a }).unwrap();
    assert!(lib.groups().iter().all(|g| g.id != a));
    assert_eq!(members(&lib, b), [2, 3]);
    assert_eq!(lib.ungrouped(), ids(&[0, 1, 4, 5, 6]));
    for k in 0..6 {
        assert!(dir.join(format!("f{k}.jpg")).is_file());
    }
    assert_eq!(
        lib.apply(EditOp::DeleteGroup { group: a }),
        Err(EditError::UnknownGroup(a))
    );
}

#[test]
fn group_emptied_by_edit_is_removed() {
    let (mut lib, a, b, _) = grouped("lib_emptied");
    // Moving every member of B into A empties B.
    lib.apply(EditOp::MoveToGroup {
        items: ids(&[2, 3]),
        group: a,
    })
    .unwrap();
    assert!(lib.groups().iter().all(|g| g.id != b));
    assert_eq!(lib.groups().len(), 1);
    assert_eq!(members(&lib, a), [0, 1, 2, 3, 4]);
    // Removing every member empties A as well.
    lib.apply(EditOp::RemoveFromGroup {
        items: ids(&[0, 1, 2, 3, 4]),
    })
    .unwrap();
    assert!(lib.groups().is_empty());
}

#[test]
fn error_item_is_never_placed_in_a_group() {
    let (mut lib, a, _, _) = grouped("lib_error_item");
    let bad = ItemId(6);
    assert_eq!(
        lib.apply(EditOp::MoveToGroup {
            items: ids(&[5, 6]),
            group: a
        }),
        Err(EditError::ItemNotDecodable(bad))
    );
    assert_eq!(
        lib.apply(EditOp::CreateGroup {
            items: ids(&[5, 6])
        }),
        Err(EditError::ItemNotDecodable(bad))
    );
    // A refused edit changes nothing.
    assert_eq!(members(&lib, a), [0, 1, 4]);
    assert_eq!(lib.groups().len(), 2);
    assert!(lib.items()[5].group.is_none());
    // Automatic results skip the error item.
    lib.replace_groups(vec![ids(&[4, 5, 6]), ids(&[6])]);
    assert_eq!(lib.groups().len(), 1);
    assert_eq!(lib.groups()[0].members, ids(&[4, 5]));
    assert!(lib.items()[6].group.is_none());
}

#[test]
fn edits_set_manually_edited_and_replace_groups_clears_it() {
    let (mut lib, a, _, _) = grouped("lib_manual_flag");
    assert!(!lib.manually_edited());
    lib.apply(EditOp::RemoveFromGroup { items: ids(&[1]) })
        .unwrap();
    assert!(lib.manually_edited());
    lib.replace_groups(vec![ids(&[0, 1])]);
    assert!(!lib.manually_edited());
    // A refused edit does not count as an edit.
    let _ = lib.apply(EditOp::DeleteGroup { group: a });
    assert!(!lib.manually_edited());
    assert_eq!(lib.groups().len(), 1);
}

#[test]
fn stack_action_visible_only_with_selected_group() {
    let (mut lib, a, b, _) = grouped("lib_action");
    assert!(!lib.stack_action_visible());
    lib.select_group(a, true);
    assert!(lib.stack_action_visible());
    assert_eq!(lib.selected_groups(), [a]);
    lib.select_group(a, false);
    assert!(!lib.stack_action_visible());
    // Deleting the only selected group hides the action as well.
    lib.select_group(b, true);
    assert!(lib.stack_action_visible());
    lib.apply(EditOp::DeleteGroup { group: b }).unwrap();
    assert!(!lib.stack_action_visible());
    assert!(lib.selected_groups().is_empty());
}

#[test]
fn locked_group_refuses_membership_edits() {
    // Moving into, moving out of, removing from, creating from and deleting
    // a locked group: each op is refused, then accepted after the unlock.
    let ops = |a: GroupId, b: GroupId| {
        [
            EditOp::MoveToGroup {
                items: ids(&[5]),
                group: a,
            },
            EditOp::MoveToGroup {
                items: ids(&[1]),
                group: b,
            },
            EditOp::RemoveFromGroup { items: ids(&[4]) },
            EditOp::CreateGroup {
                items: ids(&[0, 5]),
            },
            EditOp::DeleteGroup { group: a },
        ]
    };
    for k in 0..5 {
        let (mut lib, a, b, _) = grouped(&format!("lib_locks_{k}"));
        let op = ops(a, b)[k].clone();
        lib.lock_groups(&[a]);
        assert_eq!(
            lib.apply(op.clone()),
            Err(EditError::GroupLocked(a)),
            "{op:?}"
        );
        assert_eq!(members(&lib, a), [0, 1, 4]);
        assert_eq!(members(&lib, b), [2, 3]);
        assert!(lib.items()[5].group.is_none());
        assert!(!lib.manually_edited());
        lib.unlock_group(a);
        lib.apply(op.clone())
            .unwrap_or_else(|e| panic!("{op:?}: {e:?}"));
        assert!(lib.manually_edited());
    }
    // An edit that does not touch the locked group still works.
    let (mut lib, a, b, _) = grouped("lib_locks_other");
    lib.lock_groups(&[a]);
    lib.apply(EditOp::MoveToGroup {
        items: ids(&[5]),
        group: b,
    })
    .unwrap();
    assert_eq!(members(&lib, b), [2, 3, 5]);
}

#[test]
fn item_selection_supports_single_toggle_and_range() {
    let (mut lib, _) = fixture("lib_item_select");
    let sel = |lib: &Library| lib.selected_items().iter().map(|i| i.0).collect::<Vec<_>>();
    lib.select_item(ItemId(1), SelectMode::Single);
    assert_eq!(sel(&lib), [1]);
    lib.select_item(ItemId(3), SelectMode::Single);
    assert_eq!(sel(&lib), [3]);
    lib.select_item(ItemId(5), SelectMode::Toggle);
    assert_eq!(sel(&lib), [3, 5]);
    lib.select_item(ItemId(3), SelectMode::Toggle);
    assert_eq!(sel(&lib), [5]);
    // The range runs from the last clicked item (3) to the target and
    // replaces the selection.
    lib.select_item(ItemId(1), SelectMode::Range);
    assert_eq!(sel(&lib), [1, 2, 3]);
    lib.select_item(ItemId(5), SelectMode::Range);
    assert_eq!(sel(&lib), [3, 4, 5]);
    lib.select_item(ItemId(0), SelectMode::Single);
    assert_eq!(sel(&lib), [0]);
}
