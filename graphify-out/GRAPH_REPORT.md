# Graph Report - .  (2026-12-21)

## Corpus Check
- Large corpus: 164 files · ~570,621 words. Semantic extraction will be expensive (many Claude tokens). Consider running on a subfolder.

## Summary
- 6407 nodes · 18993 edges · 164 communities (159 shown, 5 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 890 edges (avg confidence: 0.8)
- Token cost: 0 input · 0 output

## Community Hubs (Navigation)
- list module
- nav module
- install module
- source module
- dragdrop module
- palette module
- ui module
- home module
- tree module
- sftp_tests module
- desktop_icons module
- archive module
- folder_options module
- usage module
- tabs module
- dups module
- usage module (2)
- compare module
- preview_pane module
- nav module (2)
- desktop module
- theme module
- packaged module
- data_ops module
- session module
- toolbar module
- crash module
- archive_view module
- dual module
- address_run module
- commands module
- menu module
- suggest_list module
- sftp_view module
- sidebar module
- compare_view module
- connect module
- own_cols module
- breadcrumb module
- verify module
- instance module
- places module
- update module
- item module
- suggest module
- smoke module
- rename module
- folder module
- settings module
- watchdog module
- icons module
- tags module
- shell_windows module
- access module
- desktop module (2)
- tags module (2)
- statusbar module
- com module
- sftp module
- undo module
- rtl module
- thumbs module
- undo module (2)
- wsearch module
- sftp module (2)
- access module (2)
- folder module (2)
- sftp module (3)
- archive module (2)
- settings module (2)
- main module
- rename_dialog module
- panes module
- tags_dialog module
- query module
- open_archive module
- cli module
- dups module (2)
- i18n module
- jumplist module
- shell_windows module (2)
- views module
- undo module (3)
- undo module (4)
- VERSION-1-X module
- cli module (2)
- smoke module (2)
- open_archive module (2)
- browser module
- all module
- choose_details module
- access module (3)
- undo module (5)
- usn module
- home module (2)
- panes module (2)
- shell_windows module (3)
- open_archive module (3)
- sftp_view module (2)
- smoke module (3)
- keys module
- error module
- panes module (3)
- row_icons module
- theme module (2)
- access module (4)
- CHANGELOG module
- restore-explorer module
- undo module (6)
- query module (2)
- bench-vs-explorer module
- query module (3)
- query module (4)
- undo module (7)
- ci module
- tags module (3)
- views module (2)
- sftp module (4)
- open_archive module (4)
- fuzz-soak module
- sftp-check module
- list module (2)
- views module (3)
- i18n module (2)
- shell_windows module (4)
- USER-GUIDE module
- budgets module
- soak module
- panes module (4)
- shell_windows module (5)
- make-rar-fixtures module
- smoke module (4)
- access module (5)
- process_ref module
- query module (5)
- CodingDiego.rexplorer module
- make-icon module
- panes module (5)
- views module (4)
- views module (5)
- com module (2)
- fallback module
- shell_windows module (6)
- ftp-server module
- main module (2)
- panes module (6)
- panes module (7)
- views module (6)
- ARCHITECTURE module
- ftp-check module
- home module (3)
- smoke module (5)
- theme module (3)
- open_archive module (5)
- README module
- README module (2)
- locale module
- home module (4)
- home module (5)

## God Nodes (most connected - your core abstractions)
1. `App` - 501 edges
2. `tr()` - 132 edges
3. `Pidl` - 111 edges
4. `state()` - 96 edges
5. `Theme` - 94 edges
6. `ShellItem` - 89 edges
7. `trf()` - 69 edges
8. `cur()` - 68 edges
9. `ShellFolder` - 58 edges
10. `Browser_Impl` - 55 edges

## Surprising Connections (you probably didn't know these)
- `Posted messages carry no trusted pointers` --semantically_similar_to--> `Worker results via mailbox and PostMessage`  [INFERRED] [semantically similar]
  SECURITY.md → docs/ARCHITECTURE.md
- `get()` --calls--> `Handle`  [INFERRED]
  crates/core/src/update.rs → vendor/unrar-ng/src/open_archive.rs
- `Unreleased changes` --conceptually_related_to--> `Rename several (usage)`  [INFERRED]
  CHANGELOG.md → docs/USER-GUIDE.md
- `with_archive()` --references--> `Archive`  [EXTRACTED]
  crates/core/src/archive.rs → vendor/unrar-ng/src/archive.rs
- `rar_err()` --references--> `UnrarError`  [EXTRACTED]
  crates/core/src/archive.rs → vendor/unrar-ng/src/error.rs

## Import Cycles
- 1-file cycle: `crates/core/src/com.rs -> crates/core/src/com.rs`
- 1-file cycle: `vendor/unrar-ng/src/archive.rs -> vendor/unrar-ng/src/archive.rs`
- 1-file cycle: `crates/app/src/dups.rs -> crates/app/src/dups.rs`
- 1-file cycle: `crates/app/src/suggest_list.rs -> crates/app/src/suggest_list.rs`
- 2-file cycle: `crates/app/src/nav.rs -> crates/app/src/source.rs -> crates/app/src/nav.rs`
- 2-file cycle: `crates/core/src/dups.rs -> crates/core/src/hash.rs -> crates/core/src/dups.rs`

## Hyperedges (group relationships)
- **Release pipeline from checklist to publish** — contributing_releasing, github_workflows_release_build, github_workflows_release_smoke, github_workflows_release_publish, github_release_notes [EXTRACTED 1.00]
- **Reversible Explorer take-over** — readme_install_register_split, contributing_rules_for_changes, docs_user_guide_go_back_to_explorer [INFERRED 0.95]
- **UI thread safety model** — docs_architecture_com_apartments, docs_architecture_mailbox_results, docs_architecture_generations, docs_architecture_reentrancy, docs_architecture_ui_thread_rules [EXTRACTED 1.00]
- **winget 1.2.0 manifest set** — manifests_c_codingdiego_rexplorer_1_2_0_codingdiego_rexplorer, manifests_c_codingdiego_rexplorer_1_2_0_codingdiego_rexplorer_installer, manifests_c_codingdiego_rexplorer_1_2_0_codingdiego_rexplorer_locale_en_us [EXTRACTED 1.00]

## Communities (164 total, 5 thin omitted)

### Community 0 - "list module"
Cohesion: 0.03
Nodes (178): a_chevron_click_zone_spans_the_header_height(), a_drop_that_did_nothing_records_nothing(), a_long_filter_value_is_cut_in_the_middle_of_its_menu_entry(), activate_v6(), begin_drag(), begin_rename(), can_delete(), cancel_cut() (+170 more)

### Community 1 - "nav module"
Cohesion: 0.03
Nodes (154): a_back_given_up_puts_its_history_back(), a_filter_offers_each_label_present_in_rank_order_up_to_200(), a_label_that_no_longer_exists_only_stops_matching(), a_navigation_or_home_never_selects_after_a_delete(), a_reload_selects_the_next_row_only_after_the_users_own_delete(), a_zip_opened_as_a_folder_is_no_folder_for_apply_to_folders(), apply_filters(), apply_layout() (+146 more)

### Community 2 - "install module"
Cohesion: 0.06
Nodes (125): a_0_1_4_install_upgrades_unregisters_and_uninstalls_to_the_original_base(), a_record_deletes_only_rexplorers_own_files(), a_record_removes_only_the_install_folder_and_its_parents_below_localappdata(), a_successful_update_leaves_no_backups(), a_successful_update_over_a_running_exe_moves_it_to_old(), app_paths(), apply_program(), apply_takeover() (+117 more)

### Community 3 - "source module"
Cohesion: 0.04
Nodes (118): batch(), a_cell_is_kept_only_for_a_copy_of_its_item(), archive_menu(), archive_parent(), ArchiveJob, ask_password(), browser_hwnd(), BrowserPlace (+110 more)

### Community 4 - "dragdrop module"
Cohesion: 0.05
Nodes (93): ansi_to_string(), Answers, Answers_Impl, clear_clipboard(), clipboard_cut_paths(), clipboard_paths(), clipboard_paths_for_paste(), cut_paths() (+85 more)

### Community 5 - "palette module"
Cohesion: 0.05
Nodes (85): Hook, hook_range(), i4(), id(), invoke(), Kid, kids(), object() (+77 more)

### Community 6 - "ui module"
Cohesion: 0.05
Nodes (94): start(), go(), group_ranks(), name_group(), text_ranks(), week_start(), summary(), cell() (+86 more)

### Community 7 - "home module"
Cohesion: 0.07
Nodes (88): a_reload_under_the_keyboard_keeps_the_focus(), acc_index(), acc_parent(), acc_tree(), accessible_tiles_pills_and_rows(), announce(), begin_rename(), cancel_rename() (+80 more)

### Community 8 - "tree module"
Cohesion: 0.06
Nodes (56): a_junction_reads_as_a_reparse_point_and_a_plain_folder_does_not(), create(), drop_through(), DropState, Events, Events_Impl, Inner, Inner_Impl (+48 more)

### Community 9 - "sftp_tests module"
Cohesion: 0.05
Nodes (73): AtomicUsize, a_child_that_cannot_join_its_job_is_ended(), a_folder_copy_marks_each_file_and_leaves_out_case_twins(), a_folder_inside_itself_stops_at_the_depth_cap(), a_listing_stops_between_batches(), a_new_file_takes_its_name_through_its_part_file(), a_previous_uploads_recovery_file_is_not_truncated_or_removed(), a_reply_lost_after_the_aside_rename_names_where_both_copies_are() (+65 more)

### Community 10 - "desktop_icons module"
Cohesion: 0.07
Nodes (78): arrange(), arrange_by_name(), begin_drag(), begin_rename(), cell_origin(), delete_selection(), Desk, desktop_dir() (+70 more)

### Community 11 - "archive module"
Cohesion: 0.07
Nodes (72): a_name_unrar_writes_elsewhere_never_replaces_a_file(), check_password(), children(), crc32(), dos_names_and_dotted_steps_never_land_anywhere(), dos_time_round_trip(), dos_time_to_systemtime(), drop_partial() (+64 more)

### Community 12 - "folder_options module"
Cohesion: 0.08
Nodes (86): apply(), apply_profile(), apply_to_folders(), at(), c(), create_children(), Ctl, dialog() (+78 more)

### Community 13 - "usage module"
Cohesion: 0.05
Nodes (56): a_window_is_moved_and_shrunk_into_the_work_area(), inside(), r(), HWND, RECT, WPARAM, Scroll, shift() (+48 more)

### Community 14 - "tabs module"
Cohesion: 0.08
Nodes (75): acc_tree(), accessible_tabs_and_new_button(), active(), add(), all_tabs_menu(), center(), click_without_move_keeps_order(), contrast_active_tab_is_outlined() (+67 more)

### Community 15 - "dups module"
Cohesion: 0.06
Nodes (77): BCRYPT_HASH_HANDLE, a_file_grown_past_the_first_block_since_the_walk_is_read_whole(), a_parallel_run_stopped_midway_shows_only_copies_read_to_their_end(), a_walk_skips_links_cloud_less_and_protected_files_and_finds_hard_links_by_id(), big(), cancel_stops_reading_and_keeps_what_was_confirmed(), digests(), Disk (+69 more)

### Community 16 - "usage module (2)"
Cohesion: 0.08
Nodes (82): Area, acc_tree(), activate(), activate_focus(), after_zoom(), announce(), Batch, beep() (+74 more)

### Community 17 - "compare module"
Cohesion: 0.07
Nodes (75): all(), checked(), compared(), content(), create_children(), direction(), dpi_of(), Layout (+67 more)

### Community 18 - "preview_pane module"
Cohesion: 0.07
Nodes (79): acc_tree(), accessible_pane_and_name_changes(), announce(), blend(), Bmp, cached_text(), cached_thumb(), caption_height() (+71 more)

### Community 19 - "nav module (2)"
Cohesion: 0.05
Nodes (80): PaneRef, select_all_but_one(), bin_has_items(), editable_item(), on_end_edit(), rename_item(), rename_many(), rename_several() (+72 more)

### Community 20 - "desktop module"
Cohesion: 0.06
Nodes (67): a_release_that_overtakes_the_replay_takes_the_replay_back(), Act, advance(), At, background_entries(), beyond_drag(), cursor_pos(), desktop_focus() (+59 more)

### Community 21 - "theme module"
Cohesion: 0.05
Nodes (72): apply_control(), apply_does_not_panic(), apply_list(), apply_window(), black_or_white(), blend(), card_message(), card_radius() (+64 more)

### Community 22 - "packaged module"
Cohesion: 0.06
Nodes (69): reg(), rexplorer(), Fn, Result, Vec, serve(), update_now_installs_the_checked_exe_into_a_scratch_install(), dump() (+61 more)

### Community 23 - "data_ops module"
Cohesion: 0.06
Nodes (60): BTreeMap, Answer, answer_conflict(), answer_conflict_after(), answer_conflict_within(), buttons(), conflict_answers(), FnOnce (+52 more)

### Community 24 - "session module"
Cohesion: 0.08
Nodes (61): a_tab_with_a_line_break_adds_no_lines(), a_window_writes_only_what_it_changed_over_what_the_others_wrote(), an_own_column_in_folders_txt_reads_both_ways(), cap(), clamping_and_unknown_lines(), compare_content_round_trips(), Debounce, debounce_timing() (+53 more)

### Community 25 - "toolbar module"
Cohesion: 0.10
Nodes (64): a_hidden_button_takes_no_room_and_nothing_reaches_it(), a_narrow_bar_drops_labels_from_the_end_and_keeps_every_button_in_view(), acc_parent_proc(), acc_tree(), accessible_buttons(), add_tooltips(), Button, button_rect() (+56 more)

### Community 26 - "crash module"
Cohesion: 0.06
Nodes (62): a_clean_exit_removes_its_open_record_once(), close_and_remove(), CmdLine, code_name(), command_line(), command_line_quotes_parts(), command_line_round_trips_through_argv(), convert_seh_records() (+54 more)

### Community 27 - "archive_view module"
Cohesion: 0.07
Nodes (49): ArchiveListing, browse_and_extract(), crc32(), detail_formatting(), drag_out_extracts_files_and_folders_under_the_show_dir(), entry(), extract_dir(), extract_into() (+41 more)

### Community 28 - "dual module"
Cohesion: 0.08
Nodes (61): all_views(), caption_height(), command_gate(), defer(), drag_to(), Dual, Enter, exchange() (+53 more)

### Community 29 - "address_run module"
Cohesion: 0.07
Nodes (30): app_path_roots(), candidates(), classify(), clean(), elsewhere(), exe(), ext_of(), Fake (+22 more)

### Community 30 - "commands module"
Cohesion: 0.07
Nodes (59): add_item(), added_items(), anchor(), apply_columns(), clipboard_has_files(), column_menu(), create(), created_on_disk() (+51 more)

### Community 31 - "menu module"
Cohesion: 0.09
Nodes (34): is_sep(), background_new_submenu_and_new_folder(), Built, compress_to_is_asked_for_drive_paths_and_the_menu_can_be_asked_for_a_verb(), ContextMenu, hidden_verbs_leave_the_menu(), in_bin(), in_recycle_bin() (+26 more)

### Community 32 - "suggest_list module"
Cohesion: 0.08
Nodes (56): window_text(), acc_tree(), ask(), attach(), close(), fill(), hover(), key_of() (+48 more)

### Community 33 - "sftp_view module"
Cohesion: 0.08
Nodes (51): Conn, a_busy_clipboard_is_read_again(), a_login_waits_only_for_the_same_server(), address(), askpass(), Bar, cancel_of(), conn() (+43 more)

### Community 34 - "sidebar module"
Cohesion: 0.10
Nodes (57): a_late_bookmark_answer_keeps_focus_and_scroll(), acc_tree(), accessible_rows(), best_match(), create(), current_folder_or_nearest_ancestor(), destroy_icons(), drag_mark() (+49 more)

### Community 35 - "compare_view module"
Cohesion: 0.08
Nodes (52): add_column(), again(), apart(), begin(), clear(), columns_again(), Done, each_pane() (+44 more)

### Community 36 - "connect module"
Cohesion: 0.09
Nodes (48): Choice, cloud_roots(), cloud_roots_are_real(), collect(), connect_builds_the_picked_protocol(), content(), create_children(), dialog() (+40 more)

### Community 37 - "own_cols module"
Cohesion: 0.08
Nodes (41): a_value_is_reused_while_size_and_time_hold_and_read_again_when_they_change(), a_value_shows_for_its_pidl_and_is_asked_once_for_a_row_near_the_screen(), Ask, can_copy(), compute(), copied(), copy(), copy_text() (+33 more)

### Community 38 - "breadcrumb module"
Cohesion: 0.09
Nodes (52): acc_tree(), accessible_crumbs(), create(), create_and_set_crumbs(), crumb_at_screen(), crumb_at_screen_only_crumbs(), CrumbLayout, drag_mark() (+44 more)

### Community 39 - "verify module"
Cohesion: 0.06
Nodes (46): a_bare_message_on_an_empty_queue_does_nothing(), a_payload_no_longer_wanted_is_not_left_queued(), another_windows_payload_is_not_delivered_and_a_gone_window_keeps_none(), Mailbox, Mailbox<T>, payloads_arrive_one_per_message_in_order(), Fn, HWND (+38 more)

### Community 40 - "instance module"
Cohesion: 0.08
Nodes (47): a_tab_moves_only_onto_another_rexplorer_window(), budget_signals_keep_the_first_paint_and_count_loads(), claim(), claim_group(), claim_is_exclusive(), exec(), find_main_window(), find_main_window_no_panic() (+39 more)

### Community 41 - "places module"
Cohesion: 0.09
Nodes (46): byte_size(), Collector, default_group(), default_view(), devices(), disk_space(), drive_root(), drive_row() (+38 more)

### Community 42 - "update module"
Cohesion: 0.10
Nodes (41): a_body_over_its_cap_fails_whole(), a_release_without_the_exe_or_a_wrong_one_installs_nothing(), asset_name(), check(), Current, download(), Failure, format() (+33 more)

### Community 43 - "item module"
Cohesion: 0.07
Nodes (23): a_private_dir_is_made_fresh_and_its_copies_are_never_written_over(), attributes(), cloud_state_at(), copy_stream(), is_file_name(), make_shortcut(), overlay_slot(), private_dir() (+15 more)

### Community 44 - "suggest module"
Cohesion: 0.09
Nodes (34): a_local_place_from_the_history_is_offered_as_its_path(), Action, address(), arrows_and_pages_move_and_stop_at_the_ends(), enter_tab_and_escape(), folder_part(), history_row(), Key (+26 more)

### Community 45 - "smoke module"
Cohesion: 0.05
Nodes (23): Box-Text(), Close-NewExplorers(), Col-Width(), Get-Explorers(), Get-HomePage(), Get-HomeRect(), Get-ManagedKids(), Get-NewExplorersAt() (+15 more)

### Community 46 - "rename module"
Cohesion: 0.12
Nodes (45): rules(), preview(), a_bad_or_huge_regex_is_an_error_never_a_crash(), a_cut_row_keeps_no_more_memory_than_its_bound(), a_hundred_thousand_ordinary_names_are_never_cut_short(), a_keystroke_for_10000_names_is_bounded_and_a_preview_cut_short_renames_nothing(), a_preview_row_is_bounded_whatever_is_typed(), a_regex_inside_the_limits_keeps_the_preview_fast() (+37 more)

### Community 47 - "folder module"
Cohesion: 0.07
Nodes (34): child_folder_opens_and_parent_returns(), Column, column_at(), connect_share(), desktop_root_merges_user_and_public_desktops(), enumerates_temp_dir_contents(), every_call_that_starts_something_is_a_known_one(), file_time_matches_fs() (+26 more)

### Community 48 - "settings module"
Cohesion: 0.11
Nodes (35): a_damaged_settings_file_is_kept_and_copied_once(), a_persons_theme_keys_always_win(), a_profile_write_replaces_the_file_and_leaves_no_temp_file(), a_theme_names_an_icon_folder_never_a_path_and_keeps_a_sane_font_size(), cleanup(), decode(), dir(), empty_dir_is_defaults() (+27 more)

### Community 49 - "watchdog module"
Cohesion: 0.08
Nodes (36): attach(), back_by_word(), class(), ctrl_backspace_deletes_a_word_in_a_real_edit(), delete_word(), forward_by_word(), next_boundary(), prev_boundary() (+28 more)

### Community 50 - "icons module"
Cohesion: 0.14
Nodes (40): app_fallback(), app_fallback_replaces_the_blank_page_with_the_opener(), app_icon_bitmap(), app_icon_bitmap_only_for_blank_page_items(), app_icon_index(), blue(), confined_to_corner(), dib_pixels() (+32 more)

### Community 51 - "tags module"
Cohesion: 0.13
Nodes (36): FnOnce, store(), a_newer_file_is_left_alone(), a_save_by_replacement_preserves_the_original_tag(), can_remove(), change(), Disk, edit() (+28 more)

### Community 52 - "shell_windows module"
Cohesion: 0.10
Nodes (9): Browser_Impl, IDispatch, IDispatch_Impl, IServiceProvider_Impl, ITypeInfo, Result, IWebBrowser_Impl, IWebBrowserApp_Impl (+1 more)

### Community 53 - "access module"
Cohesion: 0.12
Nodes (38): ComObject, a_set_is_a_run_of_shown_items_of_one_kind(), Accessible, annotate(), child_id(), event(), id(), is_client() (+30 more)

### Community 54 - "desktop module (2)"
Cohesion: 0.09
Nodes (23): find_list(), main(), HWND, Option, a_forged_class_chain_is_refused_live(), chain(), DesktopView, is_desktop_list() (+15 more)

### Community 55 - "tags module (2)"
Cohesion: 0.12
Nodes (25): a_rename_moves_the_entry_and_everything_below_a_folder(), at_or_below(), bytes_that_are_not_utf8_cost_only_their_line(), changes_replayed_over_another_windows_file_keep_both(), clean_note(), escape(), items(), key() (+17 more)

### Community 56 - "statusbar module"
Cohesion: 0.14
Nodes (38): acc_tree(), accessible_status_text(), button_at(), button_rects(), buttons_room(), create(), format_size(), height() (+30 more)

### Community 57 - "com module"
Cohesion: 0.08
Nodes (21): Clone, COINIT, folder_icon(), ComInit, Pidl, Drop, ITEMIDLIST, Self (+13 more)

### Community 58 - "sftp module"
Cohesion: 0.21
Nodes (20): cancelled(), download(), Entry, list(), Listing, locked(), Progress, put_file() (+12 more)

### Community 59 - "undo module"
Cohesion: 0.13
Nodes (35): could_be(), drop_record(), file_name(), holds(), intact(), is_source(), kids(), landed() (+27 more)

### Community 60 - "rtl module"
Cohesion: 0.09
Nodes (37): a_count_before_arabic_words_is_drawn_at_the_right(), a_text_reads_the_way_its_first_letter_does(), first_strong_rtl(), glyph(), ink_runs(), key(), layout(), match_dc() (+29 more)

### Community 61 - "thumbs module"
Cohesion: 0.12
Nodes (27): delivers_bitmap_and_drops_stale_generation(), Done, forget(), in_window(), message_window(), Request, Arc, AtomicU32 (+19 more)

### Community 62 - "undo module (2)"
Cohesion: 0.14
Nodes (28): a_folder_and_its_file_renamed_together_undo_and_redo_as_one(), ctrl_z(), home_hide_reverses_by_flipping_and_redoes(), id_of(), items_the_shell_cancelled_after_a_swapped_one_stay_undoable(), Log, log_ignores_a_record_while_busy(), log_ignores_virtual_empty_and_trims_oldest() (+20 more)

### Community 63 - "wsearch module"
Cohesion: 0.12
Nodes (32): below(), classify(), contains(), expand(), folder_url(), Index, like(), literal() (+24 more)

### Community 64 - "sftp module (2)"
Cohesion: 0.10
Nodes (22): Child, fail(), Job, read_packets(), resume(), Arc, AtomicBool, Box (+14 more)

### Community 65 - "access module (2)"
Cohesion: 0.12
Nodes (12): Accessible_Impl, put(), BSTR, c_void, HRESULT, IDispatch_Impl, IServiceProvider_Impl, ITypeInfo (+4 more)

### Community 66 - "folder module (2)"
Cohesion: 0.14
Nodes (18): a_parked_listing_keeps_nothing_of_its_thread_and_answers_after_rebind(), adopt_gives_libraries_their_names_here(), adopt_rebinds_only_a_folder_this_thread_cannot_call(), bound_elsewhere(), every_column_includes_ones_the_menu_leaves_out_and_asks_by_index(), is_folder_item(), list(), menu_columns_extend_the_defaults() (+10 more)

### Community 67 - "sftp module (3)"
Cohesion: 0.13
Nodes (31): Address, AddressError, answer(), available(), classify(), clean_path(), connect(), download_tree() (+23 more)

### Community 68 - "archive module (2)"
Cohesion: 0.12
Nodes (19): Cow, Glob, Pw, Archive, Archive<'a>, extension(), get_rar_extension(), is_archive() (+11 more)

### Community 69 - "settings module (2)"
Cohesion: 0.11
Nodes (21): blend(), Contrast, contrast_never_read_or_written(), format_color(), loaded_format(), missing_new_keys_take_defaults(), mix(), palettes() (+13 more)

### Community 70 - "main module"
Cohesion: 0.11
Nodes (33): address_refreshes(), arm_change(), change_reload(), check_updates(), edit_keeps_tab(), info_box(), is_command(), main() (+25 more)

### Community 71 - "rename_dialog module"
Cohesion: 0.16
Nodes (33): all(), cell(), checked(), content(), create_children(), dpi_of(), Layout, layout_of() (+25 more)

### Community 72 - "panes module"
Cohesion: 0.09
Nodes (28): a_file_bookmark_opens_its_folder_and_nothing_else_does(), answers(), create_preview(), details_text(), details_text_rows(), end_drag(), ensure_tree(), file_row_folder() (+20 more)

### Community 73 - "tags_dialog module"
Cohesion: 0.16
Nodes (33): all(), common_tags(), content(), create_children(), dpi_of(), item(), Layout, layout_of() (+25 more)

### Community 74 - "query module"
Cohesion: 0.14
Nodes (25): civil_from_days(), civil_round_trip(), compare(), date_at(), date_value(), day(), days_from_civil(), filetime() (+17 more)

### Community 75 - "open_archive module"
Cohesion: 0.08
Nodes (25): c_int, c_uint, UINT, Cursor, CursorBeforeFile, Extract, Internal<M>, List (+17 more)

### Community 76 - "cli module"
Cohesion: 0.10
Nodes (24): a_file_opens_its_folder_selected(), a_file_over_260_characters_opens_its_folder_selected(), an_unknown_switch_is_skipped_and_an_idlist_with_a_path_is_that_path(), desktop_icons_flag(), equals_forms(), errors(), every_opt_key_has_a_usage_line_and_back(), explorer_style() (+16 more)

### Community 77 - "dups module (2)"
Cohesion: 0.13
Nodes (30): can_start(), current(), duplicate_sets_are_runs_of_rows(), Dups, Found, freeable(), keepers(), on_report() (+22 more)

### Community 78 - "i18n module"
Cohesion: 0.16
Nodes (24): accels(), active(), direction_comes_from_the_meta_section(), english_table_is_well_formed(), escapes(), every_english_key_is_used(), every_key_in_code_is_english(), fuzz_check() (+16 more)

### Community 79 - "jumplist module"
Cohesion: 0.14
Nodes (27): args_of(), argv(), delete(), folder_arg(), folder_arg_quotes_paths_and_refuses_the_rest(), Labels, link(), link_app_id() (+19 more)

### Community 80 - "shell_windows module (2)"
Cohesion: 0.14
Nodes (25): answers_for_folders(), Browser, bytes(), Entry, FolderView, location(), Place, Registrar (+17 more)

### Community 81 - "views module"
Cohesion: 0.10
Nodes (21): cloud_glyph(), cloud_mark(), cloud_marks_paint_their_color_in_the_lower_left_only(), content_width(), destroy(), destroy_views(), enclosed(), ensure_starter_theme() (+13 more)

### Community 82 - "undo module (3)"
Cohesion: 0.14
Nodes (28): fixture(), a_replace_whose_copy_fails_never_leaves_the_name_empty(), an_in_place_replace_is_not_undos_when_the_names_differ_in_non_ascii_case(), an_in_place_replace_past_max_path_is_not_undos(), bin_holds(), bin_takes(), moved_back_never_overwrites(), no_bin() (+20 more)

### Community 83 - "undo module (4)"
Cohesion: 0.25
Nodes (8): name_of(), HRESULT, IFileOperationProgressSink_Impl, IShellItem, PCWSTR, Ref, Result, Sink_Impl

### Community 84 - "VERSION-1-X module"
Cohesion: 0.11
Nodes (27): CHANGELOG, rexplorer 1.3.0, 0.2.0 rename data-loss bug, Release checklist, Owner-drawn custom controls with MSAA, Explorer parity checklist, Parity: drag and drop, Parity: rename (+19 more)

### Community 85 - "cli module (2)"
Cohesion: 0.13
Nodes (25): BTreeSet, open_startup_tabs(), Args, clean(), explorer_switches(), flags(), Forward, forward_of() (+17 more)

### Community 86 - "smoke module (2)"
Cohesion: 0.10
Nodes (26): Click-SuggestRow(), Close-App(), Get-AccFull(), Get-AccRows(), Get-DualLists(), Get-FolderLine(), Get-OwnCells(), Get-ShownLists() (+18 more)

### Community 87 - "open_archive module (2)"
Cohesion: 0.21
Nodes (13): ArchiveFlags, M, PhantomData, List, UnrarResult, CursorBeforeHeader, Internal, OpenArchive (+5 more)

### Community 88 - "browser module"
Cohesion: 0.13
Nodes (16): browser_creates_and_browses(), create(), EmbeddedBrowser, Events, Events_Impl, Box, Drop, Fn (+8 more)

### Community 89 - "all module"
Cohesion: 0.12
Nodes (22): NonNull, Handle, Drop, construct(), extract_all(), preprocess_extract(), process_file(), Option (+14 more)

### Community 90 - "choose_details module"
Cohesion: 0.20
Nodes (22): blocks_uncheck(), checked(), create_children(), dpi_of(), layout(), layout_keeps_the_rows_apart_at_any_scale(), place(), register() (+14 more)

### Community 91 - "access module (3)"
Cohesion: 0.28
Nodes (6): child(), empty(), item_object(), IDispatch, Result, VARIANT

### Community 92 - "undo module (5)"
Cohesion: 0.15
Nodes (23): a_batch_undo_never_renames_an_item_swapped_while_the_shell_runs(), Fixture, item_at(), long_fixture(), rename_all_refuses_anything_but_a_file_name(), rename_batch_says_why_a_name_is_too_long_and_renames_in_a_deep_folder(), rename_names(), rename_names_number_and_keep_extensions() (+15 more)

### Community 93 - "usn module"
Cohesion: 0.14
Nodes (17): build(), build_real_volume_when_elevated(), Entry, enumerate(), parse_records(), parse_records_reads_hand_built_buffer(), rec(), AtomicBool (+9 more)

### Community 94 - "home module (2)"
Cohesion: 0.15
Nodes (23): build(), columns_by_key(), Content, edit_hidden(), Entry, hidden_keys(), hidden_list_round_trips_ignoring_case(), is_fs_path() (+15 more)

### Community 95 - "panes module (2)"
Cohesion: 0.14
Nodes (21): bookmark_places(), frequent_folders(), icon_at(), is_under(), Kind, known_folder(), one_folder_under_two_pidls_counts_once(), Place (+13 more)

### Community 96 - "shell_windows module (3)"
Cohesion: 0.10
Nodes (13): FolderView_Impl, is_one_id(), BOOL, HRESULT, IShellView, ITEMIDLIST, MSG, RECT (+5 more)

### Community 97 - "open_archive module (3)"
Cohesion: 0.16
Nodes (14): HeaderDataEx, Mode, Output, OpenArchive<List, CursorBeforeHeader>, OpenArchive<ListSplit, CursorBeforeHeader>, OpenArchive<M, CursorBeforeFile>, OpenArchive<Mode, CursorBeforeHeader>, read_header() (+6 more)

### Community 98 - "sftp_view module (2)"
Cohesion: 0.15
Nodes (15): Condvar, cache_dir(), format_time(), free_name(), Logins, new_folder(), on_copied(), picked() (+7 more)

### Community 99 - "smoke module (3)"
Cohesion: 0.13
Nodes (21): Close-Menu(), Find-Row(), Get-RowTargets(), Get-Status(), Get-SuggestPopup(), Get-Title(), Go-Address(), Go-Folder() (+13 more)

### Community 100 - "keys module"
Cohesion: 0.14
Nodes (16): ACCEL, apply(), batch_c_chords(), details_pane_chord(), explorer_view_chords(), f4_opens_the_address_history(), new_view_commands_are_rebindable(), overrides_replace_only_that_command() (+8 more)

### Community 101 - "error module"
Cohesion: 0.17
Nodes (13): ContainsNul, Code, NulError, C, Debug, Display, Error, Formatter (+5 more)

### Community 102 - "panes module (3)"
Cohesion: 0.15
Nodes (17): end_remote(), ListRow, Remote, remote_ext(), remote_subject(), resolve(), Arc, AtomicBool (+9 more)

### Community 103 - "row_icons module"
Cohesion: 0.15
Nodes (13): a_row_shows_its_placeholder_until_the_worker_posts_its_icon(), Ask, Found, RowIcons, Arc, AtomicBool, AtomicU32, Drop (+5 more)

### Community 104 - "theme module (2)"
Cohesion: 0.21
Nodes (20): band(), create_font(), face_exists(), face_of(), first_existing(), font_height(), fonts_valid(), header_font() (+12 more)

### Community 105 - "access module (4)"
Cohesion: 0.22
Nodes (18): a_held_object_outlives_the_window(), a_uia_client_reads_position_in_set(), an_item_object_answers_iaccessible2_group_position(), another_thread_gets_a_proxy_to_the_window_thread(), answers_wm_getobject_with_the_items(), bad_child_ids_are_invalid_arg(), default_action_is_posted_and_refused_when_unavailable(), i4() (+10 more)

### Community 106 - "CHANGELOG module"
Cohesion: 0.12
Nodes (18): rexplorer 0.1.0 first public release, rexplorer 0.2.0, rexplorer 1.0.0, rexplorer 1.1.0, rexplorer 1.2.0, rexplorer 1.2.1, is_elevated(), relaunch_unelevated() (+10 more)

### Community 107 - "restore-explorer module"
Cohesion: 0.22
Nodes (15): Rules for changes (never touch the real profile), Go back to Explorer and restore, Install and make-default are separate steps, Change(), Clear-Command(), Remove-Arp(), Remove-EmptyUp(), Remove-IfEmpty() (+7 more)

### Community 108 - "undo module (6)"
Cohesion: 0.26
Nodes (18): a_folder_counts_only_when_it_is_the_source_or_a_copy_of_it(), a_moved_folder_stays_when_its_old_path_is_made_again(), a_partial_move_across_volumes_is_not_a_copy(), an_empty_look_alike_folder_is_not_a_copy(), id_of_tells_a_re_made_file_apart(), landed_finds_a_moved_source_by_what_it_held(), landed_finds_a_plain_copy_and_a_keep_both_copy(), landed_refuses_what_it_cannot_prove() (+10 more)

### Community 109 - "query module (2)"
Cohesion: 0.17
Nodes (15): date(), dates_relative_and_absolute(), deep_words_also_look_in_contents(), deep_words_are_tried_after_the_cheap_filters(), extensions_and_combinations(), mm(), name_verdict_decides_only_what_the_name_decides(), nm() (+7 more)

### Community 110 - "bench-vs-explorer module"
Cohesion: 0.27
Nodes (17): Benchmark against Windows Explorer, Cell(), Close-Explorer(), Get-Pws(), Go-Explorer(), Go-Rex(), Measure-ExplorerOpen(), Measure-RexOpen() (+9 more)

### Community 111 - "query module (3)"
Cohesion: 0.18
Nodes (12): Cached, Cached<T, F>, contents_are_read_last_and_once(), fuzz_check(), glob(), has_wildcard(), in_name(), name_has() (+4 more)

### Community 112 - "query module (4)"
Cohesion: 0.21
Nodes (12): Query, Arc, Item, Iterator, Vec, Term, Test, tests() (+4 more)

### Community 113 - "undo module (7)"
Cohesion: 0.14
Nodes (17): before_perform(), confirms_recycle(), copy_into(), copy_into_reports_where_each_file_landed(), item(), item_in(), recycle_expecting(), recycle_flags() (+9 more)

### Community 114 - "ci module"
Cohesion: 0.17
Nodes (15): Contributing guide, Dependency cadence, Translation process, Vendored unrar-ng patch, Dependabot configuration, dtolnay/rust-toolchain ignored by Dependabot, windows crate family pinned, CI workflow (+7 more)

### Community 115 - "tags module (3)"
Cohesion: 0.22
Nodes (10): Change, Entry, Debug, Formatter, HashMap, Result, Vec, Saved (+2 more)

### Community 116 - "views module (2)"
Cohesion: 0.21
Nodes (13): load_icon_theme(), HashMap, HIMAGELIST, Option, Path, State, scale_source(), theme_icon() (+5 more)

### Community 117 - "sftp module (4)"
Cohesion: 0.30
Nodes (7): Attrs, Buf, parse_reply(), Reply, Option, version_extensions(), Names

### Community 118 - "open_archive module (4)"
Cohesion: 0.15
Nodes (8): EntryFlags, ExtractEvent, FileHeader, Display, Formatter, From, PathBuf, Result

### Community 119 - "fuzz-soak module"
Cohesion: 0.12
Nodes (7): redact(), String, Fuzzing the parsers (#57), Fuzz on MSVC with --sanitizer none, Fuzz and soak workflow, Fuzz job, 60-minute soak job

### Community 120 - "sftp-check module"
Cohesion: 0.18
Nodes (8): Answer-Prompts(), In-Box(), Key-Login(), Launch(), Menu-Entries(), Names(), Start-Server(), Wait-Until()

### Community 121 - "list module (2)"
Cohesion: 0.25
Nodes (15): group_runs(), Groups, groups_add_ref(), groups_cache_hint(), groups_item_group(), groups_item_group_count(), groups_item_in_group(), groups_position() (+7 more)

### Community 122 - "views module (3)"
Cohesion: 0.16
Nodes (9): on_ctrl_wheel(), on_screen(), per_row(), Range, save_profile_key(), set_view(), View, view_commands_round_trip() (+1 more)

### Community 123 - "i18n module (2)"
Cohesion: 0.22
Nodes (14): a_regional_file_is_picked_whatever_its_case_or_separator(), available(), cleanup(), direction(), init(), lang_files(), load_overlays_file_on_builtin(), resolve() (+6 more)

### Community 125 - "USER-GUIDE module"
Cohesion: 0.19
Nodes (14): Unreleased changes, Folder compare and sync design, Dual pane focused-pane funnel and lending, Own columns (SHA-256, Tags, Note, Compare), Tags and notes store (tags.txt), rexplorer's own tools (duplicates, dual pane, disk usage, SHA-256, tags, verify), User guide, Dual pane, compare and sync (usage) (+6 more)

### Community 126 - "budgets module"
Cohesion: 0.16
Nodes (10): Hang watchdog and outside-observable signals, CI build-test job, Smoke, soak and budget scripts, Folder benchmark: rexplorer vs Windows Explorer (2026-12-21), Benchmark, budgets and soak results, Performance budgets (2026-11-11), Soak runs (2026-11-11), Judge() (+2 more)

### Community 127 - "soak module"
Cohesion: 0.29
Nodes (8): Alive(), Cmd(), Count(), Go(), Iteration(), Key(), List(), Wait-Until()

### Community 128 - "panes module (4)"
Cohesion: 0.24
Nodes (12): clamp_width(), layout(), left_growth(), on_mouse_move(), pane_width_at(), right_panes(), RightPane, scale() (+4 more)

### Community 129 - "shell_windows module (5)"
Cohesion: 0.18
Nodes (8): only_a_single_id_is_taken_as_an_item(), c_void, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, GUID, PCWSTR, _SVGIO

### Community 130 - "make-rar-fixtures module"
Cohesion: 0.39
Nodes (11): Aes(), Bytes(), Check(), Concat(), Crc32(), CryptRecord(), Enc(), FileHeader() (+3 more)

### Community 131 - "smoke module (4)"
Cohesion: 0.24
Nodes (12): Get-Main(), Launch(), Launch-Dual(), Launch-Fresh(), Launch-FreshArgs(), Launch-FreshRestricted(), Launch-Grouped(), Launch-Suggest() (+4 more)

### Community 132 - "access module (5)"
Cohesion: 0.18
Nodes (8): BOOL, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, GUID, PCWSTR, Sets_Impl, IAccPropServer_Impl

### Community 133 - "process_ref module"
Cohesion: 0.36
Nodes (9): hold(), linger(), linger_while(), others(), Duration, Fn, Option, the_process_waits_for_every_reference_and_not_for_ever() (+1 more)

### Community 134 - "query module (5)"
Cohesion: 0.36
Nodes (9): Family, family_spans(), has_filter(), String, token_spans(), tokens(), tokens_know_where_they_stand(), with_filter() (+1 more)

### Community 135 - "CodingDiego.rexplorer module"
Cohesion: 0.22
Nodes (11): winget version manifest 1.0.0, winget installer manifest 1.0.0, winget en-US locale manifest 1.0.0, winget version manifest 1.1.0, winget installer manifest 1.1.0, winget en-US locale manifest 1.1.0, winget version manifest 1.2.0, winget installer manifest 1.2.0 (+3 more)

### Community 136 - "make-icon module"
Cohesion: 0.31
Nodes (10): box(), dib(), main(), paint(), png(), Draws rexplorer's icon (a ribbon folded into an R, blue with a teal face) into c, Move, lines and cubic curves on a 256 unit grid., render() (+2 more)

### Community 137 - "panes module (5)"
Cohesion: 0.27
Nodes (10): focused_selected(), format_time(), format_time_is_local_text(), on_remote_copy(), FILETIME, Listing, search_subject(), subject_of() (+2 more)

### Community 138 - "views module (4)"
Cohesion: 0.31
Nodes (9): apply(), cache_key(), is_picture(), max_images(), on_cache_hint(), on_thumb_done(), request(), row_key() (+1 more)

### Community 139 - "views module (5)"
Cohesion: 0.24
Nodes (10): eol(), ini_edits_keep_line_endings_and_spacing(), ini_key_removed_from_its_section_only(), ini_key_replaced_inserted_and_appended(), remove_ini_key(), remove_profile_key(), Result, String (+2 more)

### Community 140 - "com module (2)"
Cohesion: 0.29
Nodes (8): path_zone(), Option, Path, PWSTR, String, strret_to_string(), take_cotaskmem_string(), STRRET

### Community 141 - "fallback module"
Cohesion: 0.36
Nodes (8): explorer_exe(), forward_command_line(), open_in_explorer(), HWND, PathBuf, Result, run_explorer(), shell_open()

### Community 142 - "shell_windows module (6)"
Cohesion: 0.22
Nodes (7): FnOnce, LPARAM, LRESULT, WPARAM, wake_proc(), LPFNSVADDPROPSHEETPAGE, SHANDLE_PTR

### Community 143 - "ftp-server module"
Cohesion: 0.29
Nodes (5): Handler, log(), Read-only passive FTP server on 127.0.0.1 for scripts\ftp-check.ps1 (#36). Stand, The virtual path and the real one for `arg`; the real one is None when it would, Server

### Community 144 - "main module (2)"
Cohesion: 0.25
Nodes (9): accel(), accels(), command_args(), refresh_jump_list(), Item, Iterator, String, Vec (+1 more)

### Community 145 - "panes module (6)"
Cohesion: 0.31
Nodes (9): forget_probe(), member_subject(), on_button_down(), point(), quick_access_verb(), HWND, LPARAM, ArchiveView (+1 more)

### Community 146 - "panes module (7)"
Cohesion: 0.25
Nodes (9): hit(), on_set_cursor(), Panes, HFONT, Instant, RECT, Split, split_at() (+1 more)

### Community 147 - "views module (6)"
Cohesion: 0.28
Nodes (9): a_small_icon_is_scaled_to_the_windows_scale_not_clipped(), blend_over(), dib(), draw_small(), fit(), resample(), resample_keeps_thin_lines(), HBITMAP (+1 more)

### Community 148 - "ARCHITECTURE module"
Cohesion: 0.22
Nodes (8): Architecture overview, Threads and COM apartments, Core / app crate split, Generation numbers drop stale results, Worker results via mailbox and PostMessage, App state re-entrancy discipline, Rules that keep the UI thread free, Posted messages carry no trusted pointers

### Community 150 - "home module (3)"
Cohesion: 0.29
Nodes (6): Filter, order(), Fn, set_filter(), sort_picks_and_orders_rows(), sort_text()

### Community 151 - "smoke module (5)"
Cohesion: 0.33
Nodes (7): Get-Count(), Get-List(), Get-ListView(), Get-MedianLuma(), Get-WindowBitmap(), Save-Shot(), Set-Foreground()

### Community 152 - "theme module (3)"
Cohesion: 0.40
Nodes (4): Brushes, ctl_color(), Drop, HBRUSH

### Community 153 - "open_archive module (5)"
Cohesion: 0.47
Nodes (4): ExtractStatus, OpenArchive<Process, CursorBeforeHeader>, F, P

### Community 154 - "README module"
Cohesion: 0.40
Nodes (5): unrar-ng crate README, extract_all batch extraction API, Typestate cursor over OpenArchive, unrar-ng 0.7.7 vendored with one fix, UCM_CHANGEVOLUMEW buffer over-read fix

### Community 155 - "README module (2)"
Cohesion: 0.67
Nodes (3): Embedded Explorer view fallback, Pure shell enumeration, no filesystem fast path, Shell does the work, rexplorer draws

## Knowledge Gaps
- **23 isolated node(s):** `Cached<T, F>`, `Row`, `Server`, `super::CursorBeforeHeader`, `super::CursorBeforeFile` (+18 more)
  These have ≤1 connection - possible missing edges or undocumented components.
- **5 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `App` connect `nav module (2)` to `list module`, `nav module`, `panes module (4)`, `source module`, `palette module`, `ui module`, `panes module (5)`, `views module (4)`, `folder_options module`, `main module (2)`, `panes module (6)`, `panes module (7)`, `compare module`, `usage module (2)`, `theme module (3)`, `session module`, `dual module`, `address_run module`, `commands module`, `menu module`, `suggest_list module`, `sftp_view module`, `compare_view module`, `own_cols module`, `verify module`, `places module`, `rename module`, `tags module`, `com module`, `undo module (2)`, `settings module (2)`, `main module`, `panes module`, `dups module (2)`, `views module`, `cli module (2)`, `browser module`, `sftp_view module (2)`, `panes module (3)`, `views module (2)`, `list module (2)`, `views module (3)`?**
  _High betweenness centrality (0.255) - this node is a cross-community bridge._
- **Why does `Pidl` connect `com module` to `nav module`, `source module`, `dragdrop module`, `ui module`, `tree module`, `com module (2)`, `dups module`, `usage module (2)`, `preview_pane module`, `nav module (2)`, `desktop module`, `archive_view module`, `menu module`, `places module`, `item module`, `folder module`, `icons module`, `tags module`, `desktop module (2)`, `thumbs module`, `folder module (2)`, `panes module`, `shell_windows module (2)`, `views module`, `browser module`, `home module (2)`, `panes module (2)`, `panes module (3)`, `row_icons module`?**
  _High betweenness centrality (0.111) - this node is a cross-community bridge._
- **Why does `Theme` connect `settings module (2)` to `palette module`, `ui module`, `home module`, `folder_options module`, `tabs module`, `usage module (2)`, `compare module`, `preview_pane module`, `nav module (2)`, `theme module`, `theme module (3)`, `toolbar module`, `sidebar module`, `connect module`, `breadcrumb module`, `settings module`, `statusbar module`, `rename_dialog module`, `tags_dialog module`, `views module`, `choose_details module`, `theme module (2)`?**
  _High betweenness centrality (0.085) - this node is a cross-community bridge._
- **Are the 129 inferred relationships involving `tr()` (e.g. with `.detail()` and `acc_tree()`) actually correct?**
  _`tr()` has 129 INFERRED edges - model-reasoned connections that need verification._
- **Are the 91 inferred relationships involving `state()` (e.g. with `accessible_crumbs()` and `crumb_at_screen()`) actually correct?**
  _`state()` has 91 INFERRED edges - model-reasoned connections that need verification._
- **What connects `Cached<T, F>`, `Row`, `Server` to the rest of the system?**
  _23 weakly-connected nodes found - possible documentation gaps or missing edges._
- **Should `list module` be split into smaller, more focused modules?**
  _Cohesion score 0.03170267765692825 - nodes in this community are weakly interconnected._