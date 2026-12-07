# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Added `item::VdirRandom`, the random bytes an operation names its temporary file after (`tmp`) and a store without an id its item (`id`), and `VdirRandom::draw` (`std` feature) taking them from the system entropy source.
- Added `coroutine::VdirFsError`, a failed filesystem request and the path it named, and `coroutine::VdirIo`, the bound every coroutine runs over.
- Added `item::read::vdir_item_read`, the strict batch read `VdirClient::read_items` did on top of the coroutine in 0.3.0, and `item::list::{vdir_item_list_read, vdir_item_list_read_readable}`, the list-then-read behind 0.3.0's `list_items` and `list_readable_items`.
- Added `client::VdirClientAsync`, the async twin of `VdirClient`, and `client::IO`, the vocabulary token every client operation runs with.
- Added the `std` feature (default), holding `VdirClientStd`, getrandom and pimalaya-stream: the `client` feature alone builds the traits without `std`.
- Added `VdirClientStd::skip_sync`, off by default, acknowledging the flush requests without flushing.

  A bulk import then runs at the speed of the page cache; a power cut may lose or truncate what was written shortly before it.

### Changed

- **BREAKING**: Ported the crate onto [io-free](https://github.com/pimalaya/io-free). Every coroutine is now an `async fn(io, ..)` asking the requests of io-free's filesystem group, one path per request (`FsPathMeta`, `FsDirRead`, `FsFileRead`, `FsFileWrite`, `FsFileSync`, `FsPathRename`, `FsDirSync`, `FsFileCopy`, `FsFileRemove`, `FsDirCreate`, `FsDirRemove`), in place of `VdirCoroutine::resume` with batched `VdirYield` requests. `VdirFooBar::new(..)` becomes `vdir_foo_bar(io, ..)` with borrowed arguments (`VdirItemStore` is `item::store::vdir_item_store`, `VdirCollectionList` is `collection::list::vdir_collection_list`, and so on); errors and outputs keep their names. A host answers them over io-free's `Fs` vocabulary, or its own embedding `Fs(group io_free::fs_group)`. The `VdirCoroutine` trait, `VdirCoroutineState`, `VdirYield`, `VdirReply` and the `vdir_try!` macro are gone, as is every `UnexpectedArg` error variant and every empty `VdirFooBarOptions`; each error gains an `Fs(VdirFsError)` variant naming the path that failed.
- **BREAKING**: Stopped asking random bytes mid-coroutine (`WantsRandom`): `vdir_item_store` and `vdir_item_copy` take a `VdirRandom` drawn before the call, and so do `vdir_collection_create` and `vdir_collection_update`, which name their temporary metadata files after it; `VdirClient::collection_create` and `collection_update` draw it through `random`. `VdirItemStoreOptions` is gone: `vdir_item_store` takes its `VdirItemStoreMode` directly.
- **BREAKING**: Renamed `VdirItemRead` to `item::read::vdir_item_read_readable`; its `VdirItemReadOutput::unreadable` maps each entry it could not read to the `FsError` its read failed with, instead of listing the entries alone.
- **BREAKING**: Made `VdirClient` a trait carrying every operation over one `run` method, plus `root` and `random`; the blocking client is `VdirClientStd` (`std` feature), answering every request with pimalaya-stream's `FsHost`. Its methods take `&mut self` and borrowed arguments and are named Target_Verb: `create_collection` is `collection_create`, `delete_collection` `collection_delete`, `list_collections` `collection_list`, `rename_collection` `collection_rename`, `update_collection` `collection_update`, `locate_item` `item_locate`, `get_item` `item_get`, `list_item_entries` `item_list`, `list_items` `item_list_read`, `list_readable_items` `item_list_read_readable`, `read_items` `item_read`, `read_readable_items` `item_read_readable`, `store_item` `item_store`, `copy_item` `item_copy`, `move_item` `item_move`, `delete_item` `item_delete`; `run` takes any future. `item_locate` returns `VdirItemLocateOutput` and `item_store` `VdirItemStoreOutput` instead of tuples, `item_store` takes the `VdirItemStoreMode`, and the readable reads return `VdirItemReadOutput`, their errors `FsError`s instead of `io::Error`s.
- **BREAKING**: Renamed the variants of `VdirClientError` Target_Verb, without the crate prefix: `VdirCollectionCreate` is `CollectionCreate`, and so for `CollectionDelete`, `CollectionList`, `CollectionRename`, `CollectionUpdate`, `ItemLocate`, `ItemGet`, `ItemList`, `ItemStore`, `ItemCopy`, `ItemMove` and `ItemDelete`. It lost `Io` and `FileRead` (a read failure is now a `VdirFsError` inside the error of the operation, as `ItemRead(VdirItemReadError::Fs(_))`, `ItemList(VdirItemListError::Read(_))` or `ItemGet(VdirItemGetError::Fs(_))`), its `Random` holds a boxed error, and it gained `ItemRead`, `Fs` and `Transport`. `VdirItemListError` gained `Read`, `VdirItemGetError`, `VdirItemLocateError`, `VdirItemCopyError`, `VdirItemMoveError`, `VdirItemDeleteError`, `VdirItemStoreError` and every collection error `Fs`; `VdirItemListError` and `VdirCollectionListError` gained `NotDir`. The `Random` message names file names rather than item names.
- Changed every error to be written by hand, dropping the thiserror dependency, and to say its own level only: the error it wraps is its `source` and no longer part of its message. `VdirFsError` reads `Vdir filesystem request on <path> failed`, its `FsError` as source, and `VdirClientError::Random` reads `Failed to gather randomness for new file names`, the drawing error as source; a variant forwarding another error still reads as that error. An application prints the whole chain by walking `source`.
- **BREAKING**: Moved the client error and the blocking client into their own modules, with no re-export: `client::VdirClientError` is now `client::error::VdirClientError`, `client::VdirClientStd` is now `client::std::VdirClientStd`; the traits and `IO` stay in `client`.
- **BREAKING**: Stopped pulling `std` and getrandom with the `client` feature; the `std` feature does, with pimalaya-stream's `fs` feature. A build using `VdirClientStd` with `default-features = false` enables `std`.
- Changed a store to create its temporary file empty and new first, then write the item into it: a temporary file already there fails the store with `AlreadyExists` naming it instead of being replaced, and a missing collection is created, then the empty file again, only when that creation failed with `NotFound`, where 0.3.0's client created the parent before every write; the item is never copied for the retry. A copy creates its temporary file the same way, then copies over it.
- Changed a store whose write fails, and a copy whose copy fails, to remove their temporary file; a refused conditional store whose temporary file cannot be removed fails with its refusal, the removal logged, instead of the removal's error.
- **BREAKING**: Changed a collection create and update to write each metadata file to `<name>.<random>.tmp` (`displayname.<random>.tmp` and so on), created empty with `CreateNew` then written, where 0.3.0 wrote a fixed `displayname.tmp` with `fs::write`: two updates of one collection shared that file, one reporting success while the other's value, or an empty one, was published, and a symbolic link at that name was written through. A temporary metadata file already there now fails the operation with `AlreadyExists` naming it, and a failure removes every temporary metadata file not renamed yet.
- Changed a store minting its id (no id given) to stat the final name before the rename, whatever the mode, and fail with `AlreadyExists` naming it when anything is there, removing its temporary file: random bytes reused from an earlier store no longer replace the item it minted.
- Changed a rename failing, but for an interruption, in a store, a copy or a collection create or update, to remove the temporary file before failing with the rename's error.
- Changed a store, a copy and a collection create or update to flush each temporary file before its rename (`FsFileSync`) and the collection directory after it (`FsDirSync`).

  A write reported done survives a power cut, where 0.3.0 could leave an empty item behind its rename, at the cost of two flushes per item written through `VdirClientStd` unless `skip_sync` is set. A file flush failing removes the temporary file; a directory flush failing fails the operation naming the directory, the file in place.
- Changed an item listing (and the list-then-read) of a collection path, and a collection listing of a root, to fail with `NotDir` naming the path when something else than a directory is there, as 0.3.0 failed with `NotADirectory`; a missing path still lists nothing.
- Changed the lookups and listings to one request per path: a lookup probes the vCard file, then the iCalendar one only when needed; an item listing reads the collection and stats each item the directory read says is a regular file; a collection listing reads the root, takes the directories it lists, and reads each metadata file directly, asking what is there only when the read fails for another reason than a missing file.
- Changed the strict batch read to stop at the first entry it cannot read, where 0.3.0's client read the whole batch first.
- Changed the minimum supported Rust version to 1.92, the single MSRV of the whole Pimalaya family.

## [0.3.0] - 2026-11-13

### Added

- Added I/O-free `VdirItemRead` coroutine.

  It reads the batch of listed entries it is handed in one request and returns the items beside the entries that could not be read.

- Added `VdirItemEntry`, an item as a listing names it: id, kind, path and stat, without its bytes.

- Added `VdirFileMeta` (size, modification time, inode) with the `VdirYield::WantsFileMeta` request and its `VdirReply::FileMeta` reply.

  **Breaking** for a hand-written driver: a new request to answer, leaving out any path that is not a regular file.

- Added `VdirItemStoreMode` and the `VdirItemStoreOptions::mode` field: `Replace` (the default), `IfAbsent` and `IfUnchanged`.

  A conditional store stats the item right before its rename and fails with the new `VdirItemStoreError::Exists` or `VdirItemStoreError::Changed`, removing its temporary file. The check is not atomic.

- Added the `VdirItem::meta` field, the stat taken before the bytes were read.

  **Breaking**: a `VdirItem` struct literal needs the field.

- Added `VdirClient::list_item_entries`.

- Added `VdirClient::read_items`.

  It reads a batch of listed entries and fails when one cannot be read, leaving out only an entry whose file is gone since the listing.

- Added `VdirClient::read_readable_items`.

  It returns the items it could read beside every entry it could not, with the error each read failed with.

- Added `VdirClient::list_readable_items`, the same over a whole collection.

- Added `VdirClientError::FileRead`, naming the file a run could not read.

### Changed

- Changed `VdirItemList` to return `VdirItemEntry` values and read no item.

  **Breaking**: it stats the candidates through `WantsFileMeta` where it read them through `WantsFileRead`. `VdirClient::list_items` still returns the items, contents included.

- Changed `VdirItemStore` and `VdirItemCopy` to stage on `<id>.<ext>.<random>.tmp`.

  **Breaking** for a hand-written driver: a store always requests random bytes (8, or 24 when it mints the id) and a copy requests 8.

- Changed `VdirItemGet` to stat the item before reading it.

  **Breaking**: one more request, and a new `VdirItemGetError::Unreadable` where a file missing from the reply was returned as empty bytes.

- Changed the std client to fail a run on a file it cannot read with `VdirClientError::FileRead` where it returned `VdirClientError::Io`.

  **Breaking**: `VdirClientError` gained the `FileRead` and `VdirItemRead` variants.

- Changed `VdirClient::list_items` to leave out an item removed between its listing and its read, where it failed.

  It still fails when a listed item cannot be read for any other reason.

### Removed

- Removed the `From<(VdirPath, VdirItemKind, Vec<u8>)>` implementation of `VdirItem`, which cannot supply a stat.

### Fixed

- Fixed an item listing failing on a directory or a dangling link named like an item: only regular files are listed.

- Fixed a file named exactly .vcf or .ics being listed under an id no lookup could find: it is not an item.

- Fixed two concurrent stores or copies of one id sharing one temporary file.

- Fixed item ids reaching paths unchecked.

  `VdirItemLocate` and `VdirItemStore` refuse an id that is empty or holds a NUL or a path separator, before any request; get, copy, move and delete inherit it from the locate.

  **Breaking**: `VdirItemLocateError` and `VdirItemStoreError` gained an `InvalidId` variant.

- Fixed `VdirCollectionRename` joining its new name unchecked.

  A name that is empty, starts with a dot, or holds a NUL or a path separator is refused before any request.

  **Breaking**: `VdirCollectionRenameError` gained an `InvalidName` variant.

- Fixed `VdirItemStore` panicking on a random reply shorter than requested: it completes with `UnexpectedArg`.

## [0.2.0] - 2026-08-24

### Changed

- `VdirCollectionUpdate` writes the collection it is handed rather than only its non-empty fields: a present value is written as before, and an absent or empty one has its metadata file removed. The coroutine takes a whole `VdirCollection`, a desired state rather than a patch, so this is what its signature already promised; before it, clearing a description was a silent no-op that reported success and left the file on disk.

  **Breaking**: a caller passing a partially-filled collection used to keep the fields it left unset and now clears them. Read the collection, apply your change to it, and pass the result.

- The std client's file removal is idempotent: removing a path that does not exist is a success, since a coroutine asking for a file to be gone is satisfied by its absence.

### Fixed

- Fixed `VdirItemCopy` writing straight onto the target item name.

  The bytes went to the name the target collection is enumerated under, so a reader scanning it during the copy saw a truncated item, and a process dying mid-copy left one behind. A copy keeps the source id, so that name may already hold an item, which was destroyed rather than replaced. The copy now lands on the target's `.tmp` sibling and one rename publishes it, as the store already did, so the item under that name is either the old one or the new one.

- Fixed `VdirCollectionCreate` writing its metadata marker files straight onto their final names.

  A reader scanning a collection being created could read an empty or half-written display name and take it for the truth. Each marker file now lands on its `.tmp` sibling and is renamed into place, as `VdirCollectionUpdate` already wrote them.

## [0.1.0] - 2026-07-16

### Changed

- Refactored the crate to a no_std core plus an opt-in std client, dropping the io-fs dependency and adopting the `Wants<Action>` coroutine convention shared with io-maildir and io-m2dir.

  Coroutines emit hoisted filesystem requests (WantsDirCreate, WantsDirRemove, WantsDirExists, WantsDirRead, WantsFileExists, WantsFileRead, WantsFileCreate, WantsRename, WantsCopy, WantsFileRemove, WantsRandom). Paths flow through a new `VdirPath(String)` newtype and collections / items use `BTreeMap` / `BTreeSet`.

- Replaced the legacy free-function coroutines with a `VdirClient` std-blocking client gated behind the `client` feature.

- Aligned the coroutine layer around a shared `VdirCoroutine` trait, a `VdirCoroutineState` (`Yielded` / `Complete`), a single `VdirYield` request enum, a `VdirReply` reply enum and a `vdir_try!` macro under a new `coroutine` module. Every coroutine implements `VdirCoroutine` and is driven by `VdirClient::run`.

- Prefixed every public type with the crate scope, following the `<Domain><Target><Verb><Ext>` naming convention. Coroutines and their companions gained it (`ItemCopy` is now `VdirItemCopy`, `CollectionCreateError` is now `VdirCollectionCreateError`), and so did the data handles: `Collection` is now `VdirCollection`, `Item` is now `VdirItem` and `ItemKind` is now `VdirItemKind`.

- Gave every coroutine a dedicated `Options` struct threaded through `new(.., opts)`. The structs (`VdirItemStoreOptions`, `VdirCollectionListOptions`, etc.) are empty placeholders today, reserved for future per-coroutine options without breaking the constructor signature.

- Moved the shared collection and item handles out of the private `types` submodules into their parent modules, reached at `collection::VdirCollection` and `item::VdirItem`; the marker-file and extension constants became crate-private.

- Realigned every documentation and metadata file with the Pimalaya guidelines: the README dropped all code and now redirects to docs.rs, the lib.rs header replaced the README include as the crate architecture document, and the CONTRIBUTING guide keeps only the repository-specific feature matrix.

### Removed

- Removed the `parser` feature, the calcard dependency and the `VdirItem::as_vcard` / `as_ical` helpers. io-vdir no longer decodes item bytes; consumers run the vCard or iCalendar parser of their choice (for example vcard-rs and ical-rs) on `VdirItem::contents`.

- Removed the dependency on io-fs and the standalone `constants` module; per-domain constants now live next to the types that consume them.

- Removed the git-cliff configuration; the changelog is now maintained by hand.

## [0.0.2] - 2025-10-27

### Added

- Add missing more projects

### Removed

- Remove wrong list items filter

## [0.0.1] - 2025-07-31

### Added

- Init coroutines
- Add audit with cargo deny, set dual license
- Clean readme, contributing and security

### Changed

- Make use of thiserror, simplify imports
- Improve inline documentation
- Release v0.0.1

[unreleased]: https://github.com/pimalaya/io-vdir/compare/v0.3.0..HEAD
[0.3.0]: https://github.com/pimalaya/io-vdir/compare/v0.2.0..v0.3.0
[0.2.0]: https://github.com/pimalaya/io-vdir/compare/v0.1.0..v0.2.0
[0.1.0]: https://github.com/pimalaya/io-vdir/compare/v0.0.3..v0.1.0
[0.0.2]: https://github.com/pimalaya/io-vdir/compare/v0.0.1..v0.0.2
[0.0.1]: https://github.com/pimalaya/io-vdir/compare/root..v0.0.1
