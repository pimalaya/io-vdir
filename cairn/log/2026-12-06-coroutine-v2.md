---
cairn: log
change: coroutine-v2
landed: 2026-12-06
---

# io-vdir onto io-free

Wave 3 of io-free's cairn/changes/family-migration (owner rulings 2 and 3 of 2026-12-05) and the family alignment of 2026-12-06 (io-free cairn/changes/family-alignment, rulings 10, 11 and 13), with io-maildir's port as the template and its review's two lessons: a write never replaces a file it did not create, and an item is never copied in memory to retry a request. Capabilities moved: client (new), listing, names, writes, replies.

## What landed

- Every coroutine is an `async fn` bounded by `coroutine::VdirIo`, asking io-free's filesystem requests one path at a time. `VdirCoroutine`, `VdirCoroutineState`, `VdirYield`, `VdirReply`, `vdir_try!`, every `UnexpectedArg` variant and the empty options structs are gone. A failed request ends a coroutine with a `VdirFsError` naming the path, unless the coroutine gives it a meaning; an interruption always ends it.
- The random bytes (`WantsRandom`) are a parameter, `item::VdirRandom { tmp, id }`, with no default, given to the store, the copy and the collection create and update; `VdirRandom::draw` (`std`) takes them from getrandom.
- What 0.3.0's `VdirClient` did on top of the coroutines is coroutines: the strict batch read `vdir_item_read` beside the tolerant `vdir_item_read_readable`, and `vdir_item_list_read` and `vdir_item_list_read_readable`.
- `client::VdirClient` and `client::VdirClientAsync` (feature `client`, `no_std`, without getrandom or pimalaya-stream) carry every operation over `run`, `root` and `random`; `client::VdirClientStd` (feature `std`) answers every request with pimalaya-stream's `FsHost`.
- Writes: the temporary file of a store or a copy is created empty with `CreateNew`, then written with `Create` (the bytes handed to the host without a copy) or copied over; a missing collection is created for a store only after that creation failed with `NotFound`; a failed write, copy or rename removes the temporary file; a store minting its id probes the final name before the rename, whatever the mode; temporary metadata files are named `<name>.<random>.tmp` and staged as an item is.
- io-free and pimalaya-stream come by git pins on their `coroutine-v2` branches; the MSRV rises to 1.89. The scripted host src/coroutine/script.rs replaces the hand-driven `resume` sequences; the integration tests run on `VdirClientStd`.

Deliberate behaviour changes: randomness is given, not asked; a temporary item file already there fails the store or the copy instead of being replaced; a store creates a missing collection only after its first creation failed, where 0.3.0's client created the parent of every written file first; a failed write, copy or rename removes its temporary file; a store minting its id fails when anything is under that id, whatever the mode; a temporary metadata file is named after random bytes and created with `CreateNew`, where 0.3.0 wrote a fixed `displayname.tmp` with `fs::write` (two writers shared it, and a symbolic link there was written through); a collection create or update takes a `VdirRandom`; a listing of a path holding something else than a directory fails with `NotDir`; a refused conditional store whose temporary file cannot be removed reports its refusal, the removal logged; the strict batch read stops at its first failure; a read failure of `vdir_item_get` is its `Fs` error naming the path, where 0.3.0's client failed with `VdirClientError::FileRead`.

Kept on purpose: a store in `Replace` mode, a copy and a move replace an item already stored under the id; a copy into a missing collection fails; deleting a missing collection or item fails, as 0.3.0 did, so "Removing what is already absent is a success" is narrowed to the files a coroutine removes in passing.

## Capabilities moved

- client: new cairn/spec/client.md, with "Every operation is a coroutine over the filesystem group", "Randomness is given, not asked" and "The client traits carry every operation".
- listing: "A listing names items and reads none", "Only a regular file with a non-empty id is an item", "A batch read reports what it could not read" and "A client listing fails rather than shrinks" replaced, in per-path requests and the coroutine and trait names; the batch-read scenario "An entry missing from the reply" gave way to "An entry that cannot be read"; "A collection path that is no directory fails its listing" added.
- names: "An item id stays in its collection" replaced (refused before any request is asked).
- writes: "A write is staged and renamed" (the `CreateNew` creation, the removal on failure, the random-named metadata files, four scenarios added), "A store can be conditional" (the probe of a minted id) and "Removing what is already absent is a success" (narrowed, two scenarios added) replaced.
- replies: "A reply that does not answer the request is an error" and "What the driver could not serve is left out of the reply" removed with the batched replies; "A failed request is no empty answer" added; the file's title and intro now speak of failed requests.

## Review findings fixed (fresh review, 2026-12-06)

- A store minting its id probes the final name before the rename, whatever the mode (`coroutine::path_free`), failing with `AlreadyExists` and removing its temporary file.
- Temporary metadata files are named after the operation's random bytes and created with `CreateNew` (`collection::meta_publish`); `vdir_collection_create` and `vdir_collection_update` take a `VdirRandom`; a failure but an interruption removes every temporary metadata file not renamed yet; a stray one is ignored by both listings.
- A collection path or root holding something else than a directory fails its listing with `VdirItemListError::NotDir` or `VdirCollectionListError::NotDir`.
- A rename failing but for an interruption removes the temporary file (`coroutine::tmp_rename`): store, copy, collection create and update.
- Deleting a missing collection or item still fails, as on master; the spec narrows the removal requirement accordingly.

Regression tests in tests/integration.rs, each run first against the tree before these fixes and failing there: `a_reused_random_never_replaces_a_minted_item`, `a_failed_rename_removes_the_tmp_file`, `a_metadata_tmp_symlink_is_never_written_through`, `concurrent_metadata_updates_stage_on_distinct_files`, `listing_a_file_fails` (the last three first written against the old signatures, then brought to their final form).

## Tests

The nine `unexpected_reply_returns_error` tests and `item::store::tests::short_random_reply_returns_error` are removed: a reply of the wrong kind cannot reach an `async fn`, and random bytes are fixed-size arrays given before the call. `client::tests::only_an_operation_writing_an_item_file_of_its_own_draws_random_bytes`, added by this change, is renamed `only_an_operation_writing_a_file_of_its_own_draws_random_bytes`. Every other test of master keeps its name; the archived change's tasks.md lists the tests added and the assertions adapted. Checked against a mutation, as master cannot run them: with `tmp_create` asking `Create`, `a_temporary_file_left_behind_is_never_replaced` fails; with `tmp_write` handing a clone, `the_item_reaches_the_host_without_a_copy` fails.

## Verification

As tasks.md records: `cargo fmt`, `cargo test --all-features`, clippy `-D warnings` on every feature set, rustdoc `-D warnings`, `--no-default-features`, `--no-default-features --features client` (no pimalaya-stream, no getrandom in its tree), and cargo-deny.

## Left open

- cardamum, calendula, unfog and journal move onto the trait pair in their own rounds (wave 4).
