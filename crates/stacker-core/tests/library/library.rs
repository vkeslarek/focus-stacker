//! Library model tests: listing, group editing, selection and locks.

use stacker_core::image::{Rgb16, Rgba8};
use stacker_core::library::{
    EditError, EditOperation, GroupId, ItemId, Library, Listing, SelectMode,
};
use stacker_core::testkit::files::TestFiles;
use stacker_core_fixtures::TemporaryFolder;
use std::path::{Path, PathBuf};

/// Files written to a temporary folder and the libraries opened on them, and the lookups the
/// tests make in a library.
struct LibraryFolder;

impl LibraryFolder {
    /// A 4x4 grey image.
    fn tiny() -> Rgb16 {
        Rgb16::new(4, 4, vec![1000; 48]).unwrap()
    }

    /// Writes a raster file with the given modification time (the capture time of a file
    /// without EXIF).
    fn raster(directory: &Path, name: &str, modification_time: i64) -> PathBuf {
        let path = directory.join(name);
        TestFiles::write_image(&path, &Self::tiny()).unwrap();
        TestFiles::set_modified_time(&path, modification_time).unwrap();
        path
    }

    /// The file names of the items of `library`, in library order.
    fn names(library: &Library) -> Vec<String> {
        library
            .items()
            .iter()
            .map(|item| item.file_name.clone())
            .collect()
    }

    /// Six decodable files `f0.jpg` .. `f5.jpg` in capture order (ids 0..=5) and one
    /// undecodable `bad.cr3` (id 6, the newest). Returns the library and its directory.
    fn fixture(name: &str) -> (Library, PathBuf) {
        let directory = TemporaryFolder::create(name);
        for index in 0..6 {
            Self::raster(
                &directory,
                &format!("f{index}.jpg"),
                1_000_000 + 1000 * index,
            );
        }
        let bad = directory.join("bad.cr3");
        TestFiles::corrupt_file(&bad).unwrap();
        TestFiles::set_modified_time(&bad, 2_000_000).unwrap();
        (Library::open(Listing::scan(&directory).unwrap()), directory)
    }

    /// The item ids with the given numbers.
    fn ids(numbers: &[u32]) -> Vec<ItemId> {
        numbers.iter().map(|&number| ItemId(number)).collect()
    }

    /// The numbers of the members of `group`; fails when the group does not exist.
    fn members(library: &Library, group: GroupId) -> Vec<u32> {
        library
            .groups()
            .iter()
            .find(|candidate| candidate.id == group)
            .unwrap_or_else(|| panic!("group {group:?} does not exist"))
            .members
            .iter()
            .map(|member| member.0)
            .collect()
    }

    /// Groups [0, 1, 4] and [2, 3] over `fixture(name)`; item 5 stays ungrouped. Returns the
    /// library, the two groups and the directory.
    fn grouped(name: &str) -> (Library, GroupId, GroupId, PathBuf) {
        let (mut library, directory) = Self::fixture(name);
        library.replace_groups(vec![Self::ids(&[0, 1, 4]), Self::ids(&[2, 3])]);
        let (first_group, second_group) = (library.groups()[0].id, library.groups()[1].id);
        (library, first_group, second_group, directory)
    }
}

/// Opening a folder lists only supported image files, sorted by capture time and not by name, with the sub-folders apart and every item ungrouped.
#[test]
fn listing_filters_supported_extensions_and_sorts_by_capture_time() {
    let directory = TemporaryFolder::create("lib_listing");
    // File names sort differently from capture times on purpose.
    LibraryFolder::raster(&directory, "a_late.jpg", 3_000_000);
    LibraryFolder::raster(&directory, "C_UPPER.TIF", 1_000_000);
    LibraryFolder::raster(&directory, "b_mid.png", 2_000_000);
    let corrupt = directory.join("broken.cr3");
    TestFiles::corrupt_file(&corrupt).unwrap();
    TestFiles::set_modified_time(&corrupt, 2_500_000).unwrap();
    std::fs::write(directory.join("notes.txt"), "x").unwrap();
    std::fs::create_dir(directory.join("sub")).unwrap();

    let library = Library::open(Listing::scan(&directory).unwrap());
    assert_eq!(
        LibraryFolder::names(&library),
        ["C_UPPER.TIF", "b_mid.png", "broken.cr3", "a_late.jpg"]
    );
    assert!(library.items().iter().all(|item| item.group.is_none()));
    assert!(library.groups().is_empty());
    assert_eq!(library.subdirectories(), ["sub"]);
    assert_eq!(library.ungrouped().len(), 4);
}

/// A folder without supported images reports "No images in this folder", and a folder with one reports none.
#[test]
fn empty_directory_reports_no_images_message() {
    let only_text_file = TemporaryFolder::create("lib_empty");
    std::fs::write(only_text_file.join("notes.txt"), "x").unwrap();
    let library = Library::open(Listing::scan(&only_text_file).unwrap());
    assert_eq!(library.empty_message(), Some("No images in this folder"));

    let with_image = TemporaryFolder::create("lib_not_empty");
    LibraryFolder::raster(&with_image, "a.jpg", 1_000_000);
    let library = Library::open(Listing::scan(&with_image).unwrap());
    assert_eq!(library.empty_message(), None);
}

/// A file that cannot be decoded is an item in the error state with the decoder message, and a later thumbnail failure keeps its message while a later success makes the item ready.
#[test]
fn undecodable_file_keeps_error_state_with_message() {
    use stacker_core::library::ItemState;
    let directory = TemporaryFolder::create("lib_error");
    LibraryFolder::raster(&directory, "ok.jpg", 1_000_000);
    TestFiles::corrupt_file(&directory.join("bad.cr3")).unwrap();
    let mut library = Library::open(Listing::scan(&directory).unwrap());
    let bad = library
        .items()
        .iter()
        .find(|item| item.file_name == "bad.cr3")
        .unwrap();
    match &bad.state {
        ItemState::Error(message) => assert!(!message.is_empty()),
        other => panic!("expected the error state, got {other:?}"),
    }
    // A thumbnail failure later has the same outcome and keeps the message.
    let ok = library
        .items()
        .iter()
        .find(|item| item.file_name == "ok.jpg")
        .unwrap()
        .id;
    assert!(matches!(
        library.items()[ok.0 as usize].state,
        ItemState::Pending
    ));
    library.set_thumbnail(ok, Ok(Rgba8::new(1, 1, vec![0; 4]).unwrap()));
    assert!(matches!(
        library.items()[ok.0 as usize].state,
        ItemState::Ready(_)
    ));
    library.set_thumbnail(ok, Err("decoder said no".into()));
    match &library.items()[ok.0 as usize].state {
        ItemState::Error(message) => assert_eq!(message, "decoder said no"),
        other => panic!("expected the error state, got {other:?}"),
    }
}

/// Moving items into a group, from another group or from none, puts them in the new group in capture order and leaves the source group with the rest.
#[test]
fn move_items_changes_group_and_orders_by_capture_time() {
    let (mut library, first_group, second_group, _) = LibraryFolder::grouped("lib_move");
    // Item 0 comes from group A, item 5 was ungrouped; both are earlier or
    // later than the members of B, so the order must be recomputed.
    library
        .apply(EditOperation::MoveToGroup {
            items: LibraryFolder::ids(&[5, 0]),
            group: second_group,
        })
        .unwrap();
    assert_eq!(LibraryFolder::members(&library, second_group), [0, 2, 3, 5]);
    assert_eq!(LibraryFolder::members(&library, first_group), [1, 4]);
    assert_eq!(library.items()[0].group, Some(second_group));
    assert_eq!(library.items()[5].group, Some(second_group));
}

/// Removing items from a group ungroups exactly those items.
#[test]
fn removed_items_become_ungrouped() {
    let (mut library, first_group, _, _) = LibraryFolder::grouped("lib_remove");
    library
        .apply(EditOperation::RemoveFromGroup {
            items: LibraryFolder::ids(&[1, 4]),
        })
        .unwrap();
    assert_eq!(LibraryFolder::members(&library, first_group), [0]);
    assert_eq!(library.ungrouped(), LibraryFolder::ids(&[1, 4, 5, 6]));
    assert!(library.items()[1].group.is_none() && library.items()[4].group.is_none());
}

/// Creating a group from items gives it exactly those items in capture order, takes them from their old groups, and refuses an empty selection.
#[test]
fn create_group_contains_exactly_selection() {
    let (mut library, first_group, _, _) = LibraryFolder::grouped("lib_create");
    library
        .apply(EditOperation::CreateGroup {
            items: LibraryFolder::ids(&[5, 1]),
        })
        .unwrap();
    assert_eq!(library.groups().len(), 3);
    let new = library.groups().last().unwrap();
    assert_eq!(new.name, "Group 3");
    assert_eq!(new.members, LibraryFolder::ids(&[1, 5]));
    assert_eq!(LibraryFolder::members(&library, first_group), [0, 4]);
    assert!(
        library
            .apply(EditOperation::CreateGroup { items: vec![] })
            .is_err()
    );
}

/// Deleting a group ungroups its members, leaves the other groups and every file on disk, and refuses an unknown group.
#[test]
fn delete_group_ungroups_members_and_keeps_files() {
    let (mut library, first_group, second_group, directory) = LibraryFolder::grouped("lib_delete");
    library
        .apply(EditOperation::DeleteGroup { group: first_group })
        .unwrap();
    assert!(library.groups().iter().all(|group| group.id != first_group));
    assert_eq!(LibraryFolder::members(&library, second_group), [2, 3]);
    assert_eq!(library.ungrouped(), LibraryFolder::ids(&[0, 1, 4, 5, 6]));
    for index in 0..6 {
        assert!(directory.join(format!("f{index}.jpg")).is_file());
    }
    assert_eq!(
        library.apply(EditOperation::DeleteGroup { group: first_group }),
        Err(EditError::UnknownGroup(first_group))
    );
}

/// A group left without members by a move or a removal is removed from the library.
#[test]
fn group_emptied_by_edit_is_removed() {
    let (mut library, first_group, second_group, _) = LibraryFolder::grouped("lib_emptied");
    // Moving every member of B into A empties B.
    library
        .apply(EditOperation::MoveToGroup {
            items: LibraryFolder::ids(&[2, 3]),
            group: first_group,
        })
        .unwrap();
    assert!(
        library
            .groups()
            .iter()
            .all(|group| group.id != second_group)
    );
    assert_eq!(library.groups().len(), 1);
    assert_eq!(
        LibraryFolder::members(&library, first_group),
        [0, 1, 2, 3, 4]
    );
    // Removing every member empties A as well.
    library
        .apply(EditOperation::RemoveFromGroup {
            items: LibraryFolder::ids(&[0, 1, 2, 3, 4]),
        })
        .unwrap();
    assert!(library.groups().is_empty());
}

/// An item in the error state cannot be moved into or put into a group; the refused edit changes nothing, and automatic grouping skips the item.
#[test]
fn error_item_is_never_placed_in_a_group() {
    let (mut library, first_group, _, _) = LibraryFolder::grouped("lib_error_item");
    let bad = ItemId(6);
    assert_eq!(
        library.apply(EditOperation::MoveToGroup {
            items: LibraryFolder::ids(&[5, 6]),
            group: first_group
        }),
        Err(EditError::ItemNotDecodable(bad))
    );
    assert_eq!(
        library.apply(EditOperation::CreateGroup {
            items: LibraryFolder::ids(&[5, 6])
        }),
        Err(EditError::ItemNotDecodable(bad))
    );
    // A refused edit changes nothing.
    assert_eq!(LibraryFolder::members(&library, first_group), [0, 1, 4]);
    assert_eq!(library.groups().len(), 2);
    assert!(library.items()[5].group.is_none());
    // Automatic results skip the error item.
    library.replace_groups(vec![
        LibraryFolder::ids(&[4, 5, 6]),
        LibraryFolder::ids(&[6]),
    ]);
    assert_eq!(library.groups().len(), 1);
    assert_eq!(library.groups()[0].members, LibraryFolder::ids(&[4, 5]));
    assert!(library.items()[6].group.is_none());
}

/// A successful edit sets the manually-edited flag, replacing the groups by an automatic result clears it, and a refused edit does not set it.
#[test]
fn edits_set_manually_edited_and_replace_groups_clears_the_flag() {
    let (mut library, first_group, _, _) = LibraryFolder::grouped("lib_manual_flag");
    assert!(!library.manually_edited());
    library
        .apply(EditOperation::RemoveFromGroup {
            items: LibraryFolder::ids(&[1]),
        })
        .unwrap();
    assert!(library.manually_edited());
    library.replace_groups(vec![LibraryFolder::ids(&[0, 1])]);
    assert!(!library.manually_edited());
    // A refused edit does not count as an edit.
    let _ = library.apply(EditOperation::DeleteGroup { group: first_group });
    assert!(!library.manually_edited());
    assert_eq!(library.groups().len(), 1);
}

/// The stack action is visible only while at least one group is selected, including after the selected group is deleted.
#[test]
fn stack_action_visible_only_with_selected_group() {
    let (mut library, first_group, second_group, _) = LibraryFolder::grouped("lib_action");
    assert!(!library.stack_action_visible());
    library.select_group(first_group, true);
    assert!(library.stack_action_visible());
    assert_eq!(library.selected_groups(), [first_group]);
    library.select_group(first_group, false);
    assert!(!library.stack_action_visible());
    // Deleting the only selected group hides the action as well.
    library.select_group(second_group, true);
    assert!(library.stack_action_visible());
    library
        .apply(EditOperation::DeleteGroup {
            group: second_group,
        })
        .unwrap();
    assert!(!library.stack_action_visible());
    assert!(library.selected_groups().is_empty());
}

/// A locked group refuses every edit that moves items into or out of it, creates a group from its items or deletes it, with `GroupLocked`; the same edit works after the unlock, and an edit that leaves it alone works while it is locked.
#[test]
fn locked_group_refuses_membership_edits() {
    // Moving into, moving out of, removing from, creating from and deleting
    // a locked group: each op is refused, then accepted after the unlock.
    let operations = |first_group: GroupId, second_group: GroupId| {
        [
            EditOperation::MoveToGroup {
                items: LibraryFolder::ids(&[5]),
                group: first_group,
            },
            EditOperation::MoveToGroup {
                items: LibraryFolder::ids(&[1]),
                group: second_group,
            },
            EditOperation::RemoveFromGroup {
                items: LibraryFolder::ids(&[4]),
            },
            EditOperation::CreateGroup {
                items: LibraryFolder::ids(&[0, 5]),
            },
            EditOperation::DeleteGroup { group: first_group },
        ]
    };
    for index in 0..5 {
        let (mut library, first_group, second_group, _) =
            LibraryFolder::grouped(&format!("lib_locks_{index}"));
        let operation = operations(first_group, second_group)[index].clone();
        library.lock_groups(&[first_group]);
        assert_eq!(
            library.apply(operation.clone()),
            Err(EditError::GroupLocked(first_group)),
            "{operation:?}"
        );
        assert_eq!(LibraryFolder::members(&library, first_group), [0, 1, 4]);
        assert_eq!(LibraryFolder::members(&library, second_group), [2, 3]);
        assert!(library.items()[5].group.is_none());
        assert!(!library.manually_edited());
        library.unlock_group(first_group);
        library
            .apply(operation.clone())
            .unwrap_or_else(|error| panic!("{operation:?}: {error:?}"));
        assert!(library.manually_edited());
    }
    // An edit that does not touch the locked group still works.
    let (mut library, first_group, second_group, _) = LibraryFolder::grouped("lib_locks_other");
    library.lock_groups(&[first_group]);
    library
        .apply(EditOperation::MoveToGroup {
            items: LibraryFolder::ids(&[5]),
            group: second_group,
        })
        .unwrap();
    assert_eq!(LibraryFolder::members(&library, second_group), [2, 3, 5]);
}

/// Selecting items supports a single click, a toggle, and a range from the last clicked item that replaces the selection.
#[test]
fn item_selection_supports_single_toggle_and_range() {
    let (mut library, _) = LibraryFolder::fixture("lib_item_select");
    let selected_ids = |library: &Library| {
        library
            .selected_items()
            .iter()
            .map(|item| item.0)
            .collect::<Vec<_>>()
    };
    library.select_item(ItemId(1), SelectMode::Single);
    assert_eq!(selected_ids(&library), [1]);
    library.select_item(ItemId(3), SelectMode::Single);
    assert_eq!(selected_ids(&library), [3]);
    library.select_item(ItemId(5), SelectMode::Toggle);
    assert_eq!(selected_ids(&library), [3, 5]);
    library.select_item(ItemId(3), SelectMode::Toggle);
    assert_eq!(selected_ids(&library), [5]);
    // The range runs from the last clicked item (3) to the target and
    // replaces the selection.
    library.select_item(ItemId(1), SelectMode::Range);
    assert_eq!(selected_ids(&library), [1, 2, 3]);
    library.select_item(ItemId(5), SelectMode::Range);
    assert_eq!(selected_ids(&library), [3, 4, 5]);
    library.select_item(ItemId(0), SelectMode::Single);
    assert_eq!(selected_ids(&library), [0]);
}
