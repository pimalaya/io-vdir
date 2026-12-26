---
cairn: change
id: two-level-tests
status: active
created: 2026-12-14
---

# Two-level tests

## Why

GUIDELINES tests-002 (ruled 2026-12-14) has a crate test on two levels. Unit tests live in src/, in the `#[cfg(test)] mod tests` closing a file or its sibling tests.rs, touch no network and drive a coroutine by hand. Integration tests live in tests/ and run production code through the public interface against real implementations: for a filesystem crate, the operating system (a temporary directory on io-fs-std, randomness from io-random-std). A hand-written module standing in for a host inside an `app!` catalogue is a fake. Production code holds no test code. The owner's rulings 1 to 9 and the correction are in io-free cairn/changes/family-two-level-tests/proposal.md.

This inventory was first written before rulings 2, 5, 6, 8 and 9 and the correction; this revision applies them. What changed: the tempdir tests are integration (old Q1 answered by ruling 2), the 79 tests driven by tests/scripted/mod.rs `script`, `run` and `host` are hand-driver tests (H), not coroutine rewrites (that helper resumes a `Pump` and answers each yield in process, with no host and no filesystem), and only the `app!` catalogue modules (`ScriptedFs`, `ScriptedRandom`, `FsUnsynced`) are fakes. No code changes here.

## Counts

Before: 108 tests (src/path.rs 2, tests/client.rs 3, tests/collection.rs 25, tests/integration.rs 16, tests/item.rs 54, tests/path.rs 8), plus 13 doctests and 1 ignored (figures of the first inventory, not re-run), which this change leaves alone.

| Category | Count | Where from |
| --- | --- | --- |
| Pure unit in src/, kept | 2 | src/path.rs |
| U, unit rewrite | 9 | tests/path.rs 8, tests/client.rs 1 |
| H, hand driver in tests/ | 79 | tests/collection.rs 25, tests/item.rs 54 |
| F, fake module | 2 | tests/client.rs 1, tests/integration.rs 1 |
| D, duplicate | 10 | tests/client.rs 1, tests/integration.rs 9 |
| I, integration (OS: tempdir on io-fs-std) | 6 | tests/integration.rs |
| C, P, O, G, K | 0 | |

Category rule used here: a test running through a fake module is F unless its target is a pure function (U) or it is covered elsewhere (D).

After, if the proposals below are taken: 11 unit tests in src/ (2 + 9), 79 H tests placed per Q6 (family question), 1 to 3 new hand-driven unit tests (F rewrite and the two unit gaps below), 6 integration tests in tests/integration.rs, 11 deleted (10 D, 1 F), each with its reason.

## Tests in src/ (2, pure)

src/path.rs, `mod tests` closing the file (lines 142 to 167): `is_stem_refuses_only_what_leaves`, `is_name_refuses_what_leaves_or_hides`. They test `is_stem` and `is_name` with no I/O and conform as they are.

## Classification

### tests/path.rs (8)

| Test | Cat | Reason | Target |
| --- | --- | --- | --- |
| `join_inserts_separator` | U | Pure string join. | `VdirPath::join`, src/path.rs tests |
| `join_on_empty_skips_separator` | U | Pure. | `VdirPath::join` |
| `join_normalises_trailing_separator` | U | Pure. | `VdirPath::join` (`push`) |
| `file_name_returns_last_segment` | U | Pure. | `VdirPath::file_name` |
| `parent_returns_path_without_last_segment` | U | Pure. | `VdirPath::parent` |
| `with_file_name_replaces_last_segment` | U | Pure. | `VdirPath::with_file_name` |
| `strip_prefix_removes_leading_separator` | U | Pure. | `VdirPath::strip_prefix` |
| `components_skips_empties` | U | Pure. | `VdirPath::components` |

### tests/client.rs (3)

| Test | Cat | Reason | Target |
| --- | --- | --- | --- |
| `only_an_operation_writing_a_file_of_its_own_draws_random_bytes` | F | Runs the `VdirRun` commands on a `blocking` `app!` catalogue over the fake `ScriptedFs` and `ScriptedRandom` modules to count draws. The command bodies of `run_traits!` (draw, then the coroutine) are the behaviour; the modules stand in for the hosts. No real random host can count draws, so integration does not fit. | Rewrite by hand: each writing command's body (create, update, store, copy) asks one `RandomBytes` request of 24 bytes before its first filesystem request, the others none; `VdirRandom::draw` (src/item.rs) driven by hand, its 24 bytes split into `tmp` and `id`, a `RandomError` forwarded. Reaching a body by hand is Q1. |
| `the_commands_run_as_futures` | D | That an `app_async!` catalogue runs a `run_traits!` command as a future is io-free's behaviour; it runs here on the same fake modules. | io-free tests/run_traits.rs `a_library_command_runs_on_an_async_catalogue`; delete |
| `an_error_chain_says_each_level_once` | U | Pure `Display` and `source` of `VdirClientError`, no catalogue used. | `VdirClientError` `Display` and `Error::source`, src/client/error.rs tests |

### tests/collection.rs (25)

All H: each drives one collection coroutine through `script` or `run` of tests/scripted/mod.rs (lines 1 to 329, 329 lines: `Ask`, `Reply`, `Step`, `Run`, the step builders and the `host` pump over `Pump::<Fs>`), request for request, with no filesystem. The scenario stays as it is; only its place is open (Q6). If it moves to src/, the target is the `mod tests` closing the coroutine's file.

| Test | Cat | Coroutine file and scenario |
| --- | --- | --- |
| `create::bare_collection_creates_dir_only` | H | src/collection/create.rs: no metadata, one `DirCreate` |
| `create::metadata_collection_writes_marker_files` | H | create.rs: staged, flushed, renamed, directory flushed |
| `create::empty_metadata_fields_are_skipped` | H | create.rs: empty value writes nothing |
| `create::a_directory_that_cannot_be_made_fails_naming_it` | H | create.rs: `DirCreate` fails |
| `create::a_failed_rename_removes_the_temporary_files_left` | H | create.rs: rename fails, every temporary file removed |
| `delete::removes_collection_directory` | H | src/collection/delete.rs: one recursive `DirRemove` |
| `delete::a_missing_collection_fails_naming_it` | H | delete.rs: `NotFound` |
| `list::empty_root_yields_no_collections` | H | src/collection/list.rs |
| `list::a_missing_root_yields_no_collections` | H | list.rs: `DirRead` and `PathMeta` `NotFound` |
| `list::a_root_that_is_no_directory_fails_naming_it` | H | list.rs: `NotDir` |
| `list::bare_collection_without_metadata` | H | list.rs: only directories, metadata missing |
| `list::dotfiles_are_skipped` | H | list.rs |
| `list::metadata_is_trimmed_and_white_space_is_no_value` | H | list.rs |
| `list::a_metadata_name_that_is_no_file_gives_no_value` | H | list.rs: read fails, probe says directory |
| `list::an_unreadable_metadata_file_fails_the_listing_naming_it` | H | list.rs: `PermissionDenied` on a file |
| `rename::renames_within_same_parent` | H | src/collection/rename.rs |
| `rename::invalid_name_returns_error` | H | rename.rs: refused before any request |
| `update::writes_temp_files_then_renames` | H | src/collection/update.rs |
| `update::no_metadata_removes_every_file` | H | update.rs |
| `update::a_missing_collection_is_created_before_its_metadata` | H | update.rs: `NotFound` on create, `DirCreate`, create again |
| `update::a_removal_failing_fails_naming_the_file` | H | update.rs |
| `update::a_temporary_file_already_there_fails_the_update_naming_it` | H | update.rs: `AlreadyExists` |
| `update::a_write_failing_removes_every_temporary_file_written` | H | update.rs |
| `update::a_file_flush_failing_removes_every_temporary_file_written` | H | update.rs |
| `update::a_directory_flush_failing_fails_naming_the_collection` | H | update.rs |

### tests/item.rs (54)

All H, same helper (tests/scripted/mod.rs lines 1 to 329), same reading.

| Test | Cat | Coroutine file and scenario |
| --- | --- | --- |
| `copy::copies_located_source_through_tmp` | H | src/item/copy.rs |
| `copy::a_file_flush_failing_removes_its_tmp_file` | H | copy.rs |
| `copy::a_directory_flush_failing_fails_the_copy_naming_the_target` | H | copy.rs |
| `copy::a_failed_copy_removes_its_tmp_file_and_names_the_source` | H | copy.rs |
| `copy::a_missing_target_fails_the_copy_naming_the_tmp_file` | H | copy.rs |
| `copy::locate_error_is_forwarded` | H | copy.rs |
| `copy::a_failed_rename_removes_its_tmp_file` | H | copy.rs |
| `delete::removes_located_item` | H | src/item/delete.rs |
| `delete::a_file_gone_after_its_lookup_is_removed` | H | delete.rs |
| `delete::locate_error_is_forwarded` | H | delete.rs |
| `get::locates_then_reads_contents` | H | src/item/get.rs |
| `get::unread_file_returns_error` | H | get.rs |
| `get::a_file_gone_before_its_stat_is_unreadable` | H | get.rs |
| `get::locate_error_is_forwarded` | H | get.rs |
| `list::lists_vcf_and_ics_files_without_reading_them` | H | src/item/list.rs |
| `list::bare_extension_is_not_an_item` | H | list.rs |
| `list::entry_that_is_not_a_file_is_skipped` | H | list.rs |
| `list::empty_collection_yields_no_items` | H | list.rs |
| `list::a_missing_collection_yields_no_items` | H | list.rs |
| `list::a_collection_path_that_is_no_directory_fails_naming_it` | H | list.rs |
| `list::a_collection_path_that_cannot_be_probed_fails_naming_it` | H | list.rs |
| `list::a_listing_costs_one_read_and_one_stat_per_item` | H | list.rs: counts the requests of 50 entries (the `host` answer-by-function form) |
| `locate::found_as_vcard_returns_ok` | H | src/item/locate.rs |
| `locate::found_as_icalendar_after_the_vcard_probe` | H | locate.rs |
| `locate::not_found_returns_error` | H | locate.rs |
| `locate::an_interrupted_probe_fails` | H | locate.rs |
| `locate::every_listed_id_is_located` | H | locate.rs: drives `vdir_item_list` then `vdir_item_locate` per entry, both by hand |
| `locate::invalid_id_returns_error` | H | locate.rs: refused before any request |
| `move::moves_located_source_to_target` | H | src/item/move.rs |
| `move::locate_error_is_forwarded` | H | move.rs |
| `read::unreadable_entry_is_reported_not_fatal` | H | src/item/read.rs |
| `read::empty_batch_asks_nothing` | H | read.rs |
| `read::an_interruption_ends_the_reads` | H | read.rs |
| `read::a_strict_read_fails_naming_the_entry_and_stops` | H | read.rs |
| `read::a_strict_read_leaves_a_vanished_entry_out` | H | read.rs |
| `store::supplied_id_is_staged_flushed_then_renamed_and_its_directory_flushed` | H | src/item/store.rs |
| `store::a_file_flush_failing_removes_the_temporary_file` | H | store.rs |
| `store::an_interrupted_file_flush_leaves_the_temporary_file` | H | store.rs |
| `store::a_directory_flush_failing_fails_the_store_naming_the_directory` | H | store.rs |
| `store::generates_uuid_when_id_missing` | H | store.rs |
| `store::concurrent_stores_stage_on_distinct_names` | H | store.rs: two runs with distinct `VdirRandom`, first request compared |
| `store::a_temporary_file_already_there_fails_the_store_naming_it` | H | store.rs |
| `store::a_missing_collection_is_created_and_the_creation_asked_again` | H | store.rs |
| `store::a_write_failing_removes_the_temporary_file` | H | store.rs |
| `store::the_item_reaches_the_host_without_a_copy` | H | store.rs: pointer of the bytes in the `FileWrite` request |
| `store::if_absent_refuses_an_existing_item` | H | store.rs |
| `store::if_absent_stores_a_missing_item` | H | store.rs |
| `store::if_unchanged_stores_over_the_stat_it_was_given` | H | store.rs |
| `store::if_unchanged_refuses_a_changed_or_missing_item` | H | store.rs |
| `store::a_refused_store_keeps_its_cause_when_its_temporary_file_stays` | H | store.rs |
| `store::invalid_id_returns_error` | H | store.rs |
| `store::a_minted_id_already_there_fails_the_store_naming_it` | H | store.rs |
| `store::a_failed_rename_removes_the_temporary_file` | H | store.rs |
| `store::an_interrupted_rename_leaves_the_temporary_file` | H | store.rs |

### tests/integration.rs (16)

These run the commands on an `app!` catalogue of io-fs-std and io-random-std in a temporary directory: production code against the operating system, integration under ruling 2. A row is D only where the real filesystem adds nothing an H test and an io-fs-std test do not already pin together.

| Test | Cat | Reason | Target |
| --- | --- | --- | --- |
| `end_to_end` | I | Every command once, in order, on a real filesystem: the only run of the whole API over io-fs-std and io-random-std. | Keep. |
| `ids_and_names_stay_in_their_directory` | D | An id or name leaving its directory is refused before any request, so the filesystem is never reached. | tests/item.rs `locate::invalid_id_returns_error` (delete, move), `store::invalid_id_returns_error`, tests/collection.rs `rename::invalid_name_returns_error`, src/path.rs `is_name_refuses_what_leaves_or_hides`; delete |
| `entries_that_are_not_files_are_not_listed` | D | A directory or dangling link is skipped by kind. | tests/item.rs `list::entry_that_is_not_a_file_is_skipped`; the kind a dangling link reads as: io-fs-std tests/fs.rs `a_directory_lists_its_entries_with_their_kind`; delete |
| `unreadable_item_fails_the_listing` | I | A real `PermissionDenied` (mode 000) fails `vdir_item_list_read` naming the item and is reported by `vdir_item_list_read_readable`. It returns early, asserting nothing, when the file stays readable (root, some CI containers), see Q3. No H test drives either listing-and-read command: unit gap U1 below. | Keep; add U1. |
| `vanished_item_is_skipped` | I | An item removed for real between the listing and the read: the strict read leaves it out, the readable one reports `NotFound`. The readable half has no H test: unit gap U2 below. | Keep; add U2. |
| `entry_that_cannot_be_read_fails_the_batch` | D | A failed read fails the strict batch and is reported by the readable one; a directory read failing is io-fs-std's. | tests/item.rs `read::a_strict_read_fails_naming_the_entry_and_stops`, `read::unreadable_entry_is_reported_not_fatal`; delete |
| `entries_are_read_in_batches` | D | A read keeps the entry's stat; the batching is the caller's. | tests/item.rs `read::unreadable_entry_is_reported_not_fatal` (asserts `items[0].meta == alice.meta`); delete |
| `conditional_stores_check_the_item_on_disk` | I | The coroutine side is H (`store::if_absent_*`, `store::if_unchanged_*`); that the stat a read hands back changes when a real filesystem replaces the file only a real filesystem tells. | Keep. |
| `a_temporary_file_left_behind_is_never_replaced` | D | `AlreadyExists` on the temporary file fails the store naming it; the file keeping its bytes is `CreateNew` on a regular file. | tests/item.rs `store::a_temporary_file_already_there_fails_the_store_naming_it`; io-fs-std tests/fs.rs `a_file_is_written_whole_as_its_mode_says`; delete |
| `a_reused_random_never_replaces_a_minted_item` | D | A minted id found there fails the store. | tests/item.rs `store::a_minted_id_already_there_fails_the_store_naming_it`; delete |
| `a_failed_rename_removes_the_tmp_file` | D | A failed rename removes the temporary file. | tests/item.rs `store::a_failed_rename_removes_the_temporary_file`; delete |
| `a_metadata_tmp_symlink_is_never_written_through` | I | The coroutine half is H (`update::a_temporary_file_already_there_fails_the_update_naming_it`); that `CreateNew` refuses a symbolic link with `AlreadyExists` rather than writing through it is pinned nowhere else: io-fs-std has no such test (checked 2026-12-14, its `CreateNew` tests write regular files only). | Keep until io-fs-std pins it (Q4). |
| `concurrent_metadata_updates_stage_on_distinct_files` | I | Drives `vdir_collection_update` by hand over the real `FsHostStd`, a second update run to completion through the catalogue before the first one's rename: two updates never touch each other's temporary file, on the real filesystem. | Keep. |
| `listing_a_file_fails` | D | `NotDir` for an item listing and a collection listing. | tests/item.rs `list::a_collection_path_that_is_no_directory_fails_naming_it`, tests/collection.rs `list::a_root_that_is_no_directory_fails_naming_it`, U1 for the `list_read` path; delete |
| `a_stray_metadata_tmp_file_is_neither_item_nor_metadata` | D | `.tmp` is no item extension, metadata is read by name. | tests/item.rs `list::lists_vcf_and_ics_files_without_reading_them` (lists `displayname.0011223344556677.tmp`), tests/collection.rs `list::bare_collection_without_metadata`; delete |
| `writes_complete_with_and_without_the_flushes` | F | Its second half runs on the `skipping` catalogue over `FsUnsynced`, a hand-written module wrapping `FsHostStd` that acknowledges the flushes without flushing: a fake host. What it proves is that fake's own behaviour; the flushed half repeats `end_to_end`. | Delete, with the `unsynced` and `skipping` modules. |

### Unit gaps found while classifying

- U1, src/item/list.rs tests: `vdir_item_list_read` failing with `Read(Fs)` naming the entry, and `vdir_item_list_read_readable` reporting it beside the others, listing two entries, the first read answered `PermissionDenied`. Covers `unreadable_item_fails_the_listing` when it runs as root.
- U2, src/item/read.rs tests: `vdir_item_read_readable` reporting an entry gone since the listing with `NotFound`.

Both are hand-driven coroutine tests; they go where the H tests go (Q6).

## Test-only code

### In production files (src/)

None. src/path.rs lines 142 to 167 (26 lines) is the `mod tests` closing the file and conforms. No `#[cfg(test)]` item elsewhere, no test-only constructor or constant: `VdirFsError::new` and `VdirFileMeta: Default` are used by src/ too.

Randomness is not a seam: `VdirRandom` (src/item.rs lines 66 to 89) is an argument of each writing coroutine, and `VdirRandom::draw` asks it of the catalogue's random module. A by-hand test gives it as a value (`0xab` and `0xcd` bytes today). io-random-std is a dev-dependency used by tests/integration.rs's `app!` catalogue and the example.

### In tests/: hand driver (not a fake)

| File | Lines | Count | What |
| --- | --- | --- | --- |
| tests/scripted/mod.rs | 1 to 329 | 329 | `Ask`, `Reply`, `Step`, `Run`, `entries`, `file`, `script`, `run`, `host`, `ask_of`, `text`, `output_of`, `unit`, `random`: `host` resumes a `Pump::<Fs>` and answers each `FsYield` in process; `script` and `run` check each request against the next step. No socket, no catalogue, no filesystem. Used by the 79 H tests. |

### In tests/: fakes (to remove)

| File | Lines | Count | What | Removing it needs |
| --- | --- | --- | --- | --- |
| tests/scripted/mod.rs | 331 to 383 | 53 | `fs` module, `ScriptedFs`: a filesystem module of an `app!` catalogue answering with a function | The draw test rewritten by hand (Q1) |
| tests/scripted/mod.rs | 385 to 436 | 52 | `random` module, `ScriptedRandom`: a random module counting draws | Same |
| tests/client.rs | 31 to 65 | 35 | `blocking` and `futures` catalogues over the two fake modules, `answer`, `block_on` | The draw test rewritten, the futures test deleted |
| tests/integration.rs | 28 to 72 | 45 | `unsynced` module (`FsUnsynced`) and the `skipping` catalogue | `writes_complete_with_and_without_the_flushes` deleted |

## Integration gaps (ruling 8)

- Interoperability with another vdir implementation: no test reads a vdir another tool wrote or hands one back. vdirsyncer (in nixpkgs) syncing a Radicale container into a local directory, io-vdir listing and reading it, then storing an item that vdirsyncer syncs back to Radicale, would pin the on-disk layout (extensions, metadata file names, tmp names ignored) against a real peer. Needs a Radicale container in CI and vdirsyncer in the devshell.
- A move across filesystems: `vdir_item_move` is a rename; between two mounts the rename fails with a cross-device error and io-vdir has no copy fallback. What a caller sees is pinned by nothing. A tmpfs and a disk directory in one test would cover it, if CI offers two mounts (Q5).
- `VdirRunAsync` on real hosts: the async commands run only on the fake modules today. io-fs-std has no `ServeAsync`, so no async catalogue over the real filesystem exists to test against; this gap waits on io-fs-std.
- `vdir_item_locate` as a command: reached on the real filesystem only through `get`, `copy`, `move` and `delete`; `end_to_end` could call it once.

## Spec

cairn/spec/testing.md contradicts tests-002 on all three requirements ("Tests through the public API live in tests/", "The scripted host", "Commands run on test catalogues") and is rewritten: unit tests in the `mod tests` closing each file, coroutines driven by hand (their place per Q6), integration tests in tests/ on io-fs-std and io-random-std in a temporary directory, no fake module. cairn/spec/client.md's scenario "GIVEN a catalogue whose filesystem and random modules are scripted" is reworded to the by-hand form. CONTRIBUTING.md says the tests run "on `app!` catalogues over scripted modules", to reword.

## Questions for the owner

- Q6 (family, open): the 79 H tests and U1, U2 move to src/ (the driver copied per test module, or kept once per crate) or stay in tests/. Not decided here.
- Q1: the command layer. The `VdirRun` bodies (draw, then the coroutine) are written inside `run_traits!` and run only through a `Run` implementor. Driving them by hand means either a small `Run` implementor in src/client.rs's test module answering fixed replies (a host loop of the test's own, which the correction would call a fake), or the four writing bodies extracted into named coroutines `async fn vdir_*_drawn(io: Io<V>, ...) -> Result<_, VdirClientError>` that `run_traits!` calls, tested by hand. The second is proposed; without either, which commands draw is covered by nothing (`end_to_end` shows a store without id mints a UUID, not that a read draws none). io-oauth has the same question for its device wait command.
- Q3: `unreadable_item_fails_the_listing` passes without asserting when run as root. Keep it as is (U1 covers the coroutine), or make it fail loudly (`panic!` naming the reason) so a root CI run shows the skip?
- Q4: `a_metadata_tmp_symlink_is_never_written_through` stays as integration until io-fs-std tests that `FsFileWriteMode::CreateNew` refuses a symbolic link with `AlreadyExists`. Hand that test to io-fs-std's own inventory, then delete this one as D, or keep it here for good (it is io-vdir's safety property)?
- Q5: fill the cross-filesystem move gap (needs two mounts in CI) and the vdirsyncer interop gap (needs a Radicale container and vdirsyncer in the devshell), or leave them listed?
