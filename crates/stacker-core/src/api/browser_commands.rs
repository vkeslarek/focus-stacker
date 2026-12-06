//! The browser commands of the facade: navigation, grouping, selection, the pending question,
//! the output actions and the session-only preferences. Each is a thin wrapper over `Session`
//! and `Shell` that refuses with an `ApiError` and changes nothing when it cannot go ahead.

use super::*;

impl Stacker {
    /// Opens `directory`; while a batch runs the folder change waits for the user's answer.
    pub(super) fn open_folder(&mut self, directory: &std::path::Path) -> Result<Outcome, ApiError> {
        match self.session.open_directory(directory) {
            NavigationOutcome::ConfirmCancelBatch => self.ask(
                present::dialogs::DialogPresenter::leave_during_batch(&self.session),
            ),
            navigation => {
                self.shell.confirmation = None;
                self.navigated_to(navigation, directory)
            }
        }
    }

    /// Opens the parent of the open folder.
    pub(super) fn open_parent(&mut self) -> Result<Outcome, ApiError> {
        let parent = self
            .session
            .current_directory()
            .ok_or(ApiError::NoFolder)?
            .parent()
            .map(|parent| parent.to_path_buf())
            .ok_or(ApiError::NoFolder)?;
        self.open_folder(&parent)
    }

    /// Opens the subfolder `name` of the open folder.
    pub(super) fn open_subfolder(&mut self, name: String) -> Result<Outcome, ApiError> {
        let directory = self.session.current_directory().ok_or(ApiError::NoFolder)?;
        if !self.session.library().subdirectories().contains(&name) {
            return Err(ApiError::Blocked(format!("There is no folder {name}")));
        }
        let directory = directory.join(name);
        self.open_folder(&directory)
    }

    /// Continues a navigation the user confirmed, into the folder that is open.
    fn navigated(&mut self, navigation: NavigationOutcome) -> Result<Outcome, ApiError> {
        let directory = self
            .session
            .current_directory()
            .map(|directory| directory.to_path_buf())
            .unwrap_or_default();
        self.navigated_to(navigation, &directory)
    }

    /// Records what the shell keeps for a folder that opened or failed to open.
    fn navigated_to(
        &mut self,
        navigation: NavigationOutcome,
        directory: &std::path::Path,
    ) -> Result<Outcome, ApiError> {
        match navigation {
            NavigationOutcome::Opened => {
                self.shell
                    .folder_opened(directory, self.session.library().subdirectories());
                Ok(Outcome::Done)
            }
            NavigationOutcome::Failed(message) => {
                let name = directory.file_name().map_or_else(
                    || directory.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                self.shell.folder_failed(&name, &message);
                Err(ApiError::FolderUnreadable(message))
            }
            // Only `open_directory` answers this and the caller handled it.
            NavigationOutcome::ConfirmCancelBatch => Err(ApiError::BatchRunning),
        }
    }

    /// Selects or deselects `item`; the tiles of a locked group refuse.
    pub(super) fn select_item(
        &mut self,
        item: ItemId,
        mode: SelectMode,
    ) -> Result<Outcome, ApiError> {
        self.check_item_unlocked(item)?;
        self.session.select_item(item, mode);
        Ok(Outcome::Done)
    }

    /// Clears the selection.
    pub(super) fn clear_selection(&mut self) -> Result<Outcome, ApiError> {
        self.session.clear_selection();
        Ok(Outcome::Done)
    }

    /// Unchecks every group for stacking.
    pub(super) fn uncheck_all_groups(&mut self) -> Result<Outcome, ApiError> {
        self.session.clear_group_checks();
        Ok(Outcome::Done)
    }

    /// Checks or unchecks a group for stacking; a locked group refuses.
    pub(super) fn set_group_checked(
        &mut self,
        group: GroupId,
        checked: bool,
    ) -> Result<Outcome, ApiError> {
        let entry = self
            .session
            .library()
            .group(group)
            .ok_or(ApiError::UnknownGroup(group))?;
        if entry.locked {
            return Err(ApiError::GroupLocked(group));
        }
        self.session.select_group(group, checked);
        Ok(Outcome::Done)
    }

    /// Makes a new group of the selected frames.
    pub(super) fn new_group_from_selection(&mut self) -> Result<Outcome, ApiError> {
        let items = self.session.library().selected_items().to_vec();
        self.edit(EditOperation::CreateGroup { items })
    }

    /// Takes the selected frames out of their groups.
    pub(super) fn remove_selection_from_group(&mut self) -> Result<Outcome, ApiError> {
        let items = self.session.library().selected_items().to_vec();
        self.edit(EditOperation::RemoveFromGroup { items })
    }

    /// Moves the selection to `group` when it holds `dragged`, else the dragged frame alone.
    pub(super) fn drop_on_group(
        &mut self,
        dragged: ItemId,
        group: GroupId,
    ) -> Result<Outcome, ApiError> {
        let selected = self.session.library().selected_items();
        let items = if selected.contains(&dragged) {
            selected.to_vec()
        } else {
            vec![dragged]
        };
        self.edit(EditOperation::MoveToGroup { items, group })
    }

    /// Starts grouping the open folder, or asks first when manual edits would be lost.
    pub(super) fn group_automatically(&mut self) -> Result<Outcome, ApiError> {
        if self.session.current_directory().is_none() {
            return Err(ApiError::NoFolder);
        }
        match self.session.group_automatically() {
            GroupOutcome::Started => Ok(Outcome::Done),
            GroupOutcome::NeedsConfirmation => {
                self.ask(present::dialogs::DialogPresenter::regroup())
            }
        }
    }

    /// Stops the grouping that is running.
    pub(super) fn stop_grouping(&mut self) -> Result<Outcome, ApiError> {
        if !self.session.grouping_running() {
            return Err(ApiError::Blocked("Grouping is not running".into()));
        }
        self.session.stop_grouping();
        Ok(Outcome::Done)
    }

    /// Answers the pending question with its confirm button.
    pub(super) fn confirm(&mut self) -> Result<Outcome, ApiError> {
        let held = self
            .shell
            .confirmation
            .take()
            .ok_or(ApiError::NoConfirmation)?;
        match held.kind {
            ConfirmKind::Regroup => {
                self.session.confirm_regroup();
                Ok(Outcome::Done)
            }
            ConfirmKind::LeaveDuringBatch => match self.session.resolve_navigation(true) {
                Some(navigation) => self.navigated(navigation),
                None => Ok(Outcome::Done),
            },
        }
    }

    /// Answers the pending question with its cancel button.
    pub(super) fn dismiss(&mut self) -> Result<Outcome, ApiError> {
        let held = self
            .shell
            .confirmation
            .take()
            .ok_or(ApiError::NoConfirmation)?;
        if held.kind == ConfirmKind::LeaveDuringBatch {
            self.session.resolve_navigation(false);
        }
        Ok(Outcome::Done)
    }

    /// Asks the platform to show the stacked file of `group`.
    pub(super) fn reveal_output(&mut self, group: GroupId) -> Result<Outcome, ApiError> {
        if self.session.library().group(group).is_none() && !self.shell.outputs.contains_key(&group)
        {
            return Err(ApiError::UnknownGroup(group));
        }
        self.shell
            .reveal(group)
            .map(Outcome::Effect)
            .ok_or(ApiError::NoOutput(group))
    }

    /// Asks the platform to open the `stacked` folder of the open folder.
    pub(super) fn open_output_folder(&mut self) -> Result<Outcome, ApiError> {
        let directory = self.session.current_directory().ok_or(ApiError::NoFolder)?;
        Ok(Outcome::Effect(Effect::OpenPath(directory.join("stacked"))))
    }

    /// Sets the thumbnail size of the browser.
    pub(super) fn set_thumbnail_size(&mut self, pixels: u32) -> Result<Outcome, ApiError> {
        self.shell.set_thumbnail_size(pixels);
        Ok(Outcome::Done)
    }

    /// Sets the colour theme.
    pub(super) fn set_theme(&mut self, theme: ThemeChoice) -> Result<Outcome, ApiError> {
        self.shell.theme = theme;
        Ok(Outcome::Done)
    }
}
