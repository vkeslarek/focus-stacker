# focus-stacker proofs

**HEAD**: f70d2ea
**Tree**: clean
**Shell**: /bin/sh
**Result**: 89 pass, 4 fail

| Check | Proof | Result |
| --- | --- | --- |
| C1 | `run core / test listing_filters_supported_extensions_and_sorts_by_capture_time ... ok` | pass |
| C2 | `run core / test thumbnails_arrive_for_every_listed_item ... ok` | pass |
| C3 | `run ui / test browser_tile_shows_thumbnail_and_file_name ... ok` | pass |
| C4 | `run core / test navigation_replaces_listing_and_discards_groups ... ok` | pass |
| C5 | `run core / test undecodable_file_keeps_error_and_is_never_grouped ... ok` | pass |
| C6 | `run core / test error_item_is_never_placed_in_a_group ... ok` | pass |
| C7 | `run ui / test error_tile_shows_badge_with_decoder_message ... ok` | pass |
| C8 | `run core / test empty_directory_reports_no_images_message ... ok` | pass |
| C9 | `run ui / test empty_folder_shows_no_images_message ... ok` | pass |
| C10 | `run core / test thumbnails_pending_until_worker_delivers ... ok` | pass |
| C11 | `run ui / test pending_tiles_show_placeholder_and_window_handles_clicks ... ok` | pass |
| C12 | `run core / test auto_grouping_separates_scenes_and_keeps_brackets_together ... ok` | pass |
| C13 | `run real / test real_grouping_matches_ground_truth ... ok` | pass |
| C14 | `run core / test unmatched_item_stays_ungrouped ... ok` | pass |
| C15 | `run core / test focus_sweep_with_5_percent_magnification_stays_one_group ... ok` | pass |
| C16 | `run core / test camera_lens_focal_or_size_change_splits_groups ... ok` | pass |
| C17 | `run core / test regroup_after_manual_edit_requires_confirmation ... ok` | pass |
| C18 | `run ui / test regroup_confirmation_dialog_gates_replace ... ok` | pass |
| C19 | `run core / test grouping_reports_progress_and_session_stays_usable ... ok` | pass |
| C20 | `run ui / test grouping_progress_is_shown ... ok` | pass |
| C21 | `run core / test move_items_changes_group_and_orders_by_capture_time ... ok` | pass |
| C22 | `run ui / test drag_onto_group_moves_selected_tiles ... ok` | pass |
| C23 | `run core / test removed_items_become_ungrouped ... ok` | pass |
| C24 | `run core / test create_group_contains_exactly_selection ... ok` | pass |
| C25 | `run core / test delete_group_ungroups_members_and_keeps_files ... ok` | pass |
| C26 | `run core / test group_emptied_by_edit_is_removed ... ok` | pass |
| C27 | `run core / test source_files_are_never_modified ... ok` | pass |
| C28 | `run core / test stack_action_visible_only_with_selected_group ... ok` | pass |
| C29 | `run ui / test focus_stacking_button_follows_group_selection ... ok` | pass |
| C30 | `run core / test open_wizard_covers_selected_groups ... ok` | pass |
| C31 | `run ui / test focus_stacking_opens_wizard_for_selected_groups ... ok` | pass |
| C32 | `run core / test batch_writes_one_tiff_per_group ... ok` | pass |
| C33 | `run core / test group_output_is_written_at_a4_path_with_crop_dimensions ... ok` | pass |
| C34 | `run core / test rerun_never_overwrites_existing_output ... ok` | pass |
| C35 | `run core / test tiff_is_rgb16_deflate_with_icc ... ok` | pass |
| C36 | `run core / test icc_profile_maps_bt709_ramp_to_srgb ... ok` | pass |
| C37 | `run core / test fusion_matches_float_reference_within_rounding ... ok` | pass |
| C38 | `run core / test each_frame_gets_transform_of_chosen_mode ... ok` | pass |
| C39 | `run core / test aligned_pixels_are_interpolated_exactly_once ... ok` | pass |
| C40 | `run core / test similarity_recovery_within_half_pixel_at_2000px ... ok` | pass |
| C41 | `run core / test depth_map_fusion_psnr_at_least_35db ... ok` | pass |
| C42 | `run core / test pyramid_fusion_psnr_at_least_35db ... ok` | pass |
| C43 | `run core / test depth_map_output_within_input_min_max ... ok` | pass |
| C84 | `run realspeed / test real_img1_stacks_within_90_seconds ... ok` | pass |
| C86 | `run realspeed / test real_img1_fast_alignment_matches_reference ... ok` | pass |
| C85 | `run core / test align_params_live_in_stack_settings_with_documented_defaults ... ok` | pass |
| C82 | `run core / test depth_map_has_no_seam_at_band_boundaries ... ok` | pass |
| C83 | `run core / test pyramid_has_no_seam_at_band_boundaries ... ok` | pass |
| C44 | `run core / test batch_reports_state_and_progress_per_group ... ok` | pass |
| C45 | `run ui / test processing_step_lists_group_states_and_progress ... ok` | pass |
| C46 | `run core / test cancel_stops_batch_without_partial_tiff ... ok` | pass |
| C47 | `run core / test failed_group_records_reason_and_batch_continues ... ok` | pass |
| C48 | `run core / test locked_group_refuses_membership_edits ... ok` | pass |
| C49 | `run core / test groups_are_locked_while_queued_or_processing ... ok` | pass |
| C50 | `run realmem / test real_groups_stack_under_5gb_peak_rss ... ok` | **fail** |
| C51 | `run core / test every_frame_classified_with_three_metric_families ... ok` | pass |
| C52 | `run core / test processing_leaves_excluded_frames_out_of_blend ... ok` | pass |
| C53 | `run core / test displaced_region_frame_is_excluded ... ok` | pass |
| C54 | `run core / test different_scene_frame_is_excluded ... ok` | pass |
| C55 | `run core / test clean_stack_is_all_included ... ok` | pass |
| C56 | `run real / test real_groups_exclude_only_img_9769 ... ok` | **fail** |
| C57 | `run real / test real_group_injected_outliers_are_excluded ... ok` | pass |
| C58 | `run core / test wizard_steps_are_frames_method_processing ... ok` | pass |
| C59 | `run ui / test wizard_stepper_highlights_current_step ... ok` | pass |
| C60 | `run core / test frames_step_runs_no_analysis ... ok` | pass |
| C61 | `run ui / test frames_step_is_ready_at_once ... ok` | pass |
| C62 | `run core / test frames_step_lists_all_frames_toggled_on ... ok` | pass |
| C63 | `run ui / test frames_step_lists_frames_with_toggles ... ok` | pass |
| C64 | `run core / test next_blocked_below_two_frames_with_message ... ok` | pass |
| C65 | `run ui / test next_disabled_with_group_message ... ok` | pass |
| C66 | `run core / test method_step_exposes_modes_methods_and_default_params ... ok` | pass |
| C67 | `run ui / test method_step_shows_modes_methods_and_params ... ok` | pass |
| C68 | `run core / test back_keeps_toggles_and_choices ... ok` | pass |
| C69 | `run core / test start_aligns_toggled_on_and_blends_non_excluded ... ok` | pass |
| C70 | `run core / test closing_before_processing_writes_nothing_and_keeps_groups ... ok` | pass |
| C71 | `run core / test processing_end_exposes_final_states_outliers_and_close ... ok` | pass |
| C72 | `run ui / test processing_step_shows_final_states_outliers_and_close ... ok` | pass |
| C87 | `run core / test reinclude_refuses_group_reusing_alignment ... ok` | pass |
| C88 | `run ui / test processing_step_reinclude_refuses_group ... ok` | pass |
| C73 | `run core / test frame_decode_failure_in_batch_is_excluded_and_group_continues ... ok` | pass |
| C74 | `run core / test undecodable_frame_is_excluded_with_decoder_message ... ok` | pass |
| C75 | `run core / test unwritable_stacked_dir_fails_group_with_os_error ... ok` | pass |
| C76 | `run core / test frames_of_different_pixel_dimensions_align ... ok` | pass |
| C77 | `run core / test navigation_during_batch_asks_to_cancel ... ok` | pass |
| C78 | `run ui / test navigating_during_batch_asks_before_cancelling ... ok` | pass |
| C79 | `run real / test raw_decode_applies_ad001_parameters ... ok` | pass |
| C80 | `run real / test real_cr3_decodes_to_16bit_rgb ... ok` | pass |
| C81 | `run core / test raster_is_converted_to_bt709_curve_16bit ... ok` | pass |
| Run real | `cargo test -p stacker-core --features real-data --test real_decode --test real_grouping --test real_outliers -` | **fail** - exit 101 |
| Run realmem | `cargo test --release -p stacker-core --features real-data --test real_memory -- --test-threads=1` | **fail** - exit 101 |
| Build | `CARGO_BUILD_JOBS=2 cargo build --workspace --all-targets` | pass |
| Build | `CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets --all-features -- -D warnings` | pass |
| Build | `cargo fmt --all -- --check` | pass |

## Output

`Run core` - exit 0

```
     Running tests/fusion_pmax.rs (target/debug/build/stacker-core/1621c26403e11bd2/out/fusion_pmax-1621c26403e11bd2)
     Running tests/grouping.rs (target/debug/build/stacker-core/1dd76a1b5906f626/out/grouping-1dd76a1b5906f626)
     Running tests/io.rs (target/debug/build/stacker-core/adf3eff95847307c/out/io-adf3eff95847307c)
     Running tests/library.rs (target/debug/build/stacker-core/1f81fde42c3e4756/out/library-1f81fde42c3e4756)
     Running tests/outlier.rs (target/debug/build/stacker-core/8ff82bed7c925453/out/outlier-8ff82bed7c925453)
     Running tests/pipeline.rs (target/debug/build/stacker-core/aeaaa36835bdf338/out/pipeline-aeaaa36835bdf338)
     Running tests/real_decode.rs (target/debug/build/stacker-core/735df71c0f046724/out/real_decode-735df71c0f046724)
     Running tests/real_grouping.rs (target/debug/build/stacker-core/dc644f117b5ecadf/out/real_grouping-dc644f117b5ecadf)
     Running tests/real_memory.rs (target/debug/build/stacker-core/b16c0de54de37868/out/real_memory-b16c0de54de37868)
     Running tests/real_outliers.rs (target/debug/build/stacker-core/1ace77f32cc2a060/out/real_outliers-1ace77f32cc2a060)
     Running tests/real_speed.rs (target/debug/build/stacker-core/3bd9c849903a7283/out/real_speed-3bd9c849903a7283)
     Running tests/session.rs (target/debug/build/stacker-core/045cb4772bf0df7e/out/session-045cb4772bf0df7e)
     Running tests/session_stack.rs (target/debug/build/stacker-core/50d881fd505f5544/out/session_stack-50d881fd505f5544)
     Running tests/wizard.rs (target/debug/build/stacker-core/a1f0f72238463b8a/out/wizard-a1f0f72238463b8a)
   Doc-tests stacker_core
```

`Run ui` - exit 0

```
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2m 19s
     Running unittests src/lib.rs (target/debug/build/stacker-ui/b86c6f9a4ffc0613/out/stacker_ui-b86c6f9a4ffc0613)
     Running unittests src/main.rs (target/debug/build/stacker-ui/d7181940de6e953d/out/stacker_ui-d7181940de6e953d)
     Running tests/app.rs (target/debug/build/stacker-ui/6a7e40904e4f5c07/out/app-6a7e40904e4f5c07)
     Running tests/bridge.rs (target/debug/build/stacker-ui/d506e5adb9146e40/out/bridge-d506e5adb9146e40)
     Running tests/browser.rs (target/debug/build/stacker-ui/33a7b3723577efde/out/browser-33a7b3723577efde)
     Running tests/groups.rs (target/debug/build/stacker-ui/95af1febcb048156/out/groups-95af1febcb048156)
     Running tests/thumb_image.rs (target/debug/build/stacker-ui/d5a993d61d8c2ea7/out/thumb_image-d5a993d61d8c2ea7)
     Running tests/toolbar.rs (target/debug/build/stacker-ui/f76e15e7bd66c24d/out/toolbar-f76e15e7bd66c24d)
     Running tests/ui.rs (target/debug/build/stacker-ui/17c439d01222ea42/out/ui-17c439d01222ea42)
     Running tests/wizard_frames.rs (target/debug/build/stacker-ui/1fe4943121d67874/out/wizard_frames-1fe4943121d67874)
     Running tests/wizard_method.rs (target/debug/build/stacker-ui/c05a5482f6871217/out/wizard_method-c05a5482f6871217)
     Running tests/wizard_processing.rs (target/debug/build/stacker-ui/884c6bd34f6f527e/out/wizard_processing-884c6bd34f6f527e)
     Running tests/wizard_shell.rs (target/debug/build/stacker-ui/7145f9ba4dcdd910/out/wizard_shell-7145f9ba4dcdd910)
   Doc-tests stacker_ui
```

`Run real` - exit 101

```
IMG4: IMG_9769.CR3 is Suspect, expected Excluded
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    real_groups_exclude_only_img_9769

test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 295.78s

   Compiling stacker-core v0.1.0 (/home/keslarek/Git/focus-stacker/crates/stacker-core)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 3.44s
     Running tests/real_decode.rs (target/debug/build/stacker-core/a76091f21ea03cdc/out/real_decode-a76091f21ea03cdc)
     Running tests/real_grouping.rs (target/debug/build/stacker-core/de0f60eccb684762/out/real_grouping-de0f60eccb684762)
     Running tests/real_outliers.rs (target/debug/build/stacker-core/07bdb6631ee9d023/out/real_outliers-07bdb6631ee9d023)
error: test failed, to rerun pass `-p stacker-core --test real_outliers`
```

`Run realspeed` - exit 0

```
running 2 tests
test real_img1_fast_alignment_matches_reference ... ok
test real_img1_stacks_within_90_seconds ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 191.75s

   Compiling stacker-core v0.1.0 (/home/keslarek/Git/focus-stacker/crates/stacker-core)
    Finished `release` profile [optimized] target(s) in 6.81s
     Running tests/real_speed.rs (target/release/build/stacker-core/fd920dad5aa7ea1a/out/real_speed-fd920dad5aa7ea1a)
```

`Run realmem` - exit 101

```

thread 'real_groups_stack_under_5gb_peak_rss' (1105676) panicked at crates/stacker-core/tests/real_memory.rs:230:5:
peak RSS 5203 MB reaches 5 GB
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    real_groups_stack_under_5gb_peak_rss

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1129.41s

   Compiling stacker-core v0.1.0 (/home/keslarek/Git/focus-stacker/crates/stacker-core)
    Finished `release` profile [optimized] target(s) in 1.43s
     Running tests/real_memory.rs (target/release/build/stacker-core/e9d9ff794f067cec/out/real_memory-e9d9ff794f067cec)
error: test failed, to rerun pass `-p stacker-core --test real_memory`
```
