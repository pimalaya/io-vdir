---
cairn: tasks
change: two-level-tests
---

# Tasks

- [ ] Owner rulings: family Q6 answered by ruling 10 (H tests stay in tests/ on one shared driver); Q1 (command bodies by hand), Q3 (root skip), Q4 (symbolic link test in io-fs-std), Q5 (gaps to fill) of proposal.md still open
- [x] Record the test counts before, per binary: unit 2, client 3, collection 25, integration 16, item 54, path 8, doctests 13 and 1 ignored, with the defaults and all features (re-run 2026-12-14, same figures)
- [x] src/path.rs tests: the 8 `VdirPath` tests of tests/path.rs beside `is_stem` and `is_name` (U)
- [x] src/client/error.rs tests: `an_error_chain_says_each_level_once` (U)
- [ ] Per Q1: extract the four writing command bodies into named coroutines called by `run_traits!` (no behaviour change), then test by hand which commands draw (four writes one 24-byte draw first, the others none) and `VdirRandom::draw` splitting its bytes and forwarding a `RandomError`, replacing `only_an_operation_writing_a_file_of_its_own_draws_random_bytes` (F); then delete tests/client.rs, its `blocking` catalogue, the `fs` and `random` modules of tests/scripted/mod.rs and the `client` `[[test]]` entry of Cargo.toml
- [x] Unit gaps U1 (tests/item.rs `list`: `an_item_that_cannot_be_read_fails_the_listing_naming_it`, `an_item_that_cannot_be_read_is_reported_beside_the_listed_ones`, plus `a_listing_and_read_of_a_path_that_is_no_directory_fails_naming_it` for the `list_read` path of `listing_a_file_fails`) and U2 (tests/item.rs `read`: `a_readable_read_reports_a_vanished_entry_as_not_found`), driven by hand
- [x] Per Q6 (ruling 10): the 79 H tests of tests/collection.rs and tests/item.rs, and U1, U2, stay in tests/ on tests/scripted/mod.rs; scenarios unchanged
- [x] Delete the fakes not bound to Q1: tests/client.rs `futures` catalogue and `block_on`, the scripted modules' `ServeAsync` impls, tests/integration.rs `unsynced` and `skipping`
- [x] Delete the 10 D tests and the F test `writes_complete_with_and_without_the_flushes`, each covering test checked to exist first; delete tests/path.rs once emptied (tests/client.rs keeps the Q1 test)
- [x] Keep the 6 I tests of tests/integration.rs: `end_to_end`, `unreadable_item_fails_the_listing`, `vanished_item_is_skipped`, `conditional_stores_check_the_item_on_disk`, `a_metadata_tmp_symlink_is_never_written_through` (until io-fs-std pins it, Q4), `concurrent_metadata_updates_stage_on_distinct_files`
- [ ] Per Q4, hand the io-fs-std test of `CreateNew` refusing a symbolic link to io-fs-std's own inventory
- [x] Integration gap `vdir_item_locate` once in `end_to_end`: already there (`locate alice`)
- [ ] Integration gaps per Q5: the vdirsyncer and Radicale interop test and the cross-filesystem move if ruled; `VdirRunAsync` on real hosts once io-fs-std serves async
- [x] Spec: delta.md rewriting cairn/spec/testing.md and removing the scenario "Commands as futures" of cairn/spec/client.md, folded into spec/ (the scripted catalogue scenario of client.md stays while Q1 is open)
- [x] Docs: CONTRIBUTING.md and the src/lib.rs header describe the two levels
- [x] Inline paths: `io_free::app!` and `io_free::run_traits!` imported (src/client.rs, doc examples, README, CHANGELOG, example, tests), serde derives imported under the `serde` gate, the other inline paths of src/item/read.rs and the tests imported
- [x] Gate: `cargo fmt --check`, clippy on all targets with warnings denied (all features, none, `client`, `serde`, default), tests (all, none, `client`, default), doc with warnings denied, `cargo deny check`, cairn/verify.sh
- [x] Counts after, per binary: unit 11, client 1, collection 25, integration 6, item 58, doctests 13 and 1 ignored; 11 deleted (10 D, 1 F) and 4 added, in the log
- [x] Write cairn/log/2026-12-14-two-level-tests.md
- [ ] Once Q1, Q3, Q4 and Q5 are ruled and carried out: set `status: landed`, archive the change

## D covers

- tests/client.rs `the_commands_run_as_futures`: io-random-std tests/random.rs `asynchronous::a_library_command_runs_on_an_async_catalogue` (moved out of io-free)
- tests/integration.rs `entries_that_are_not_files_are_not_listed`: io-fs-std tests/fs.rs `a_directory_lists_its_entries_with_their_kind` (with tests/item.rs `list::entry_that_is_not_a_file_is_skipped`)
- tests/integration.rs `a_temporary_file_left_behind_is_never_replaced`: io-fs-std tests/fs.rs `a_file_is_written_whole_as_its_mode_says` (with tests/item.rs `store::a_temporary_file_already_there_fails_the_store_naming_it`)
