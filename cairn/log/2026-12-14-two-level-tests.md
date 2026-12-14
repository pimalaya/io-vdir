---
cairn: log
change: two-level-tests
landed: 2026-12-14
---

# Two levels of tests

io-vdir follows GUIDELINES tests-002 and the family rulings of 2026-12-14 (io-free cairn/changes/family-two-level-tests): unit tests in src/, coroutine tests driven by hand in tests/ on one shared driver (ruling 10), integration tests on io-fs-std and io-random-std in a temporary directory. No production behaviour changed. The change stays active: the rows bound to owner questions Q1, Q3, Q4 and Q5 are left as they were.

- Moved to src/: the 8 `VdirPath` tests of tests/path.rs into src/path.rs (tests/path.rs deleted), `an_error_chain_says_each_level_once` into src/client/error.rs.
- Added, driven by hand: in tests/item.rs `list`, `an_item_that_cannot_be_read_fails_the_listing_naming_it`, `an_item_that_cannot_be_read_is_reported_beside_the_listed_ones` (gap U1) and `a_listing_and_read_of_a_path_that_is_no_directory_fails_naming_it`; in `read`, `a_readable_read_reports_a_vanished_entry_as_not_found` (gap U2).
- Deleted as duplicates, each cover checked to exist: tests/client.rs `the_commands_run_as_futures` (io-free tests/run_traits.rs `a_library_command_runs_on_an_async_catalogue`), with the `futures` catalogue, `block_on` and the scripted modules' `ServeAsync` impls; tests/integration.rs `ids_and_names_stay_in_their_directory`, `entries_that_are_not_files_are_not_listed`, `entry_that_cannot_be_read_fails_the_batch`, `entries_are_read_in_batches`, `a_temporary_file_left_behind_is_never_replaced`, `a_reused_random_never_replaces_a_minted_item`, `a_failed_rename_removes_the_tmp_file`, `listing_a_file_fails`, `a_stray_metadata_tmp_file_is_neither_item_nor_metadata` (covers in the change's proposal).
- Deleted with its fake: tests/integration.rs `writes_complete_with_and_without_the_flushes`, its `writes` helper, the `unsynced` module (`FsUnsynced`, a host acknowledging the flushes without flushing) and the `skipping` catalogue.
- Kept for the owner: tests/client.rs `only_an_operation_writing_a_file_of_its_own_draws_random_bytes` on the scripted `fs` and `random` modules (Q1), `unreadable_item_fails_the_listing` returning early as root (Q3), `a_metadata_tmp_symlink_is_never_written_through` (Q4), the interop and cross-filesystem gaps (Q5). `vdir_item_locate` already ran once in `end_to_end`.
- Paths: `io_free::app!` and `io_free::run_traits!` imported and called bare (src/client.rs, the fourteen doc examples, README, CHANGELOG, the example and the tests), `serde::Serialize`/`Deserialize` derives imported under the `serde` gate, and the other inline paths of src/item/read.rs and the tests imported.
- Docs: src/lib.rs and CONTRIBUTING describe the two levels.

Tests, per binary, before then after (all features and defaults alike): unit 2 then 11, tests/client.rs 3 then 1, tests/collection.rs 25 then 25, tests/integration.rs 16 then 6, tests/item.rs 54 then 58, tests/path.rs 8 then gone, doctests 13 and 1 ignored unchanged; 108 then 101 (10 duplicates and 1 fake test deleted, 4 added). With no features: unit 10, collection 25, item 58, doctests 13. Clippy clean with `-D warnings` on all, default, none, `client` and `serde` alone; rustdoc clean with `-D warnings`; cargo deny passes.

Capabilities moved: testing (two levels, hand driver, no module standing in for a host), client (scenario "Commands as futures" removed).
