---
cairn: delta
change: coroutine-v2
---

# Delta

## ADDED Requirements

Capability: client (a new cairn/spec/client.md).

### Requirement: Every operation is a coroutine over the filesystem group

Every Vdir operation SHALL be an `async fn` over io-free, bounded by `VdirIo`, asking the requests of io-free's filesystem group, one path per request, and nothing else: no randomness, no clock, no lock. A failed request SHALL end the coroutine with a `VdirFsError` naming the path it asked, its `err` the group's `FsError`, unless the coroutine gives that failure a meaning of its own, which its documentation states. A request answered `FsError::Interrupted` SHALL end the coroutine at once, whatever meaning it gives other failures.

#### Scenario: A read interrupted in a batch

- GIVEN two entries to read, the host interrupting the first read
- WHEN `vdir_item_read_readable` reads them
- THEN it fails with the interruption naming the first path and asks no other read

### Requirement: Randomness is given, not asked

The random bytes a store, a copy, a collection create or a collection update names its temporary files after, and a store without an id its item, SHALL be given to the coroutine before it runs as a `VdirRandom`: the same bytes give the same names. `VdirRandom` SHALL have no default, and each operation SHALL be given fresh bytes of its own: an operation given the bytes of an earlier one names the files of that one, and fails rather than replace them (a store minting its id finds the item minted first, a write finds a temporary file still there). `VdirRandom::draw` (`std`) SHALL take them from the system entropy source.

#### Scenario: Two stores of one id given distinct bytes

- GIVEN two stores of the id alice given distinct `VdirRandom`s
- WHEN both stage their bytes
- THEN their first requests create two distinct temporary files

#### Scenario: Two stores without an id given the same bytes

- GIVEN a store without an id that completed, given some `VdirRandom`
- WHEN a second store without an id is given the same bytes
- THEN it fails with `AlreadyExists` naming the item the first one minted, which keeps its bytes, and leaves no temporary file

### Requirement: The client traits carry every operation

`VdirClient` and `VdirClientAsync` SHALL carry every operation as a default method running one coroutine over io-free's `Fs` vocabulary through `run`, collections listed under the root `root` gives, drawing random bytes through `random` only for the operations that may write a file of their own (item store and copy, collection create and update). Both traits and `VdirClientError` SHALL build with the `client` feature alone, without `std`, getrandom or pimalaya-stream. `VdirClientStd`, under `std`, SHALL answer every request with pimalaya-stream's `FsHost` and draw the bytes with `VdirRandom::draw`.

#### Scenario: A client of its own

- GIVEN a client implementing `run`, `root` and `random` over a host of its own
- WHEN it lists collections, moves and deletes an item, renames and deletes a collection, then stores an item without an id, copies one, creates and updates a collection
- THEN only the store, the copy, the create and the update draw random bytes, and the stored item is named after them

Capability: listing.

### Requirement: A collection path that is no directory fails its listing

An item listing of a collection path, and a collection listing of a root, SHALL list nothing when nothing is there, and SHALL fail with `NotDir` naming the path when something else than a directory is there, symbolic links followed. A directory read finding no directory fails with `FsError::NotFound` either way, so only then SHALL the path be stat'd to tell the two apart; a stat failing for another reason than a missing path fails the listing naming it.

#### Scenario: A collection path that is a regular file

- GIVEN a regular file at the path of a collection
- WHEN its items are listed, or listed and read
- THEN the listing fails with `VdirItemListError::NotDir` naming that path

Capability: replies.

### Requirement: A failed request is no empty answer

A coroutine SHALL tell a missing path (`FsError::NotFound`) from a path it cannot reach for another reason, and SHALL NOT take a failed read for empty bytes. A listing skips an entry whose stat fails, a batch read reports an entry whose read fails, a read by id fails naming the path.

#### Scenario: A metadata file that cannot be read

- GIVEN a collection whose `displayname` is a regular file the host may not read
- WHEN the collections are listed
- THEN the listing fails naming `displayname` and the permission error

## MODIFIED Requirements

Capability: listing.

### Requirement: A listing names items and reads none

An item listing SHALL return, for each item of the collection, its id, its kind, its path and the stat of its file, and SHALL NOT ask for the bytes of any item. Reading SHALL be a separate step over the entries the caller hands in, so the caller sizes each batch.

#### Scenario: A large collection

- GIVEN a collection of 5,000 items
- WHEN it is listed
- THEN one directory read and one stat request per item were asked, and no read

### Requirement: Only a regular file with a non-empty id is an item

A listing SHALL return a directory entry only when its name is `<id>.vcf` or `<id>.ics` with a non-empty id, the directory read says a regular file is behind it, links followed, and its stat still does. A directory named like an item, a dangling link, a metadata file and a leftover temporary file are not items, and only the entries the directory read gives as regular files are stat'd. A file named exactly .vcf or .ics is not one either: the dot opens its name, it does not close a stem, so it has no id.

#### Scenario: A directory named like an item

- GIVEN a collection holding the item alice.vcf, a directory folder.ics and a dangling link dangling.vcf
- WHEN it is listed
- THEN only alice is returned, only alice.vcf was stat'd, and no error is raised

### Requirement: A batch read reports what it could not read

`vdir_item_read_readable` SHALL return the items it read beside each entry it could not, with the `FsError` its read failed with, and SHALL NOT fail but on an interruption, nor substitute empty bytes. `vdir_item_read` SHALL instead fail on the first entry it cannot read, naming its path, but leave out without failing an entry whose file is gone (`FsError::NotFound`). Reading one item by id (`vdir_item_get`) SHALL fail naming the path.

#### Scenario: An entry that cannot be read

- GIVEN a batch read of two entries
- WHEN the host fails the read of the second with a permission error
- THEN `vdir_item_read_readable` completes with the first item and reports the second entry with that error

### Requirement: A client listing fails rather than shrinks

`VdirClient::item_list_read` and `VdirClient::item_read` (`vdir_item_list_read` and `vdir_item_read`) SHALL fail, naming the path and the error, when a listed entry cannot be read. A caller that compares listings takes a missing item for a deleted one, so a listing that aborts is safe and one that silently shrinks is not. An entry whose file no longer exists when it is read was deleted since the listing: it is gone, and SHALL be left out without failing.

`VdirClient::item_list_read_readable` and `VdirClient::item_read_readable` SHALL instead return the items they could read together with every entry they could not and the error its read failed with, the vanished ones included, so the caller holds both. Every other operation reading a file (a metadata file of a listed collection, an item by id) SHALL fail on a file it cannot read, naming its path.

#### Scenario: An item without read permission

- GIVEN a collection holding alice and bob, alice's file not readable
- WHEN it is listed with `item_list_read`
- THEN the listing fails naming alice's path and the permission error
- AND `item_list_read_readable` returns bob beside the entry of alice and that error

#### Scenario: An item removed after the listing

- GIVEN the entries of a listing, one of whose files was removed since
- WHEN they are read with `item_read`
- THEN the other items are returned and no error is raised

Capability: names.

### Requirement: An item id stays in its collection

An item id SHALL be refused, before any request is asked, when it is empty or holds a NUL or a path separator: `/` on every platform, `\` and the drive or stream colon on Windows only, `\` staying a valid character elsewhere. Locate refuses it, and so do get, copy, move and delete, which locate first. Store refuses a supplied id the same way; an id it mints is a UUID and always passes.

The item extension is always appended to an id, so what passes can only name an item file of the collection. A leading dot is therefore valid (`..` names the file ...vcf), and so is an id resembling a metadata or temporary file name (`displayname` names the item file displayname.vcf).

#### Scenario: An id pointing into another collection

- GIVEN the collections contacts and work under one root, work holding the item bob
- WHEN the item `../work/bob` is deleted from contacts
- THEN the delete fails with an invalid id error, no request was asked and bob is still there

#### Scenario: A stored id pointing outside the collection

- GIVEN a store into contacts with the id `../escaped`
- WHEN it runs
- THEN it fails with an invalid id error before any request, and nothing was written

Capability: writes.

### Requirement: A write is staged and renamed

Every file entering a vdir SHALL be written to a temporary sibling carrying the `.tmp` extension and renamed onto its final name: an item written from a caller's bytes, an item copied from another collection, and a metadata file written by a collection create or update alike. A reader listing the collection SHALL never observe a name it recognises as an item or a metadata file until every byte behind that name is there. The vdir format asks for exactly this, since it has no other way to keep a reader from seeing half a file.

The temporary name of an item SHALL be built from the `tmp` bytes of the `VdirRandom` the operation is given, `<id>.<ext>.<random>.tmp`, so two writers of one id given distinct bytes never share a temporary file. The temporary item file SHALL first be created empty with `FsFileWriteMode::CreateNew`, a file there failing the operation with `AlreadyExists` naming it, so a write never replaces a file it did not create; then a store SHALL write its bytes into it with `FsFileWriteMode::Create`, handed to the host without a copy, and a copy SHALL copy the source over it. A write, a copy or a rename failing but for an interruption SHALL remove the temporary file, the operation failing with that error. A store into a collection whose directory is missing SHALL create it, with its missing parents, only after the creation of its empty file failed with `NotFound`, then create that file again; a copy into a missing collection fails. A writer that dies leaves its own temporary file behind, which no later write reuses or removes.

The temporary name of a metadata file SHALL be built from the same `tmp` bytes, `<name>.<random>.tmp` (`displayname.<random>.tmp`, `description.<random>.tmp`, `color.<random>.tmp`), and staged as an item is: created empty with `FsFileWriteMode::CreateNew`, a file or a symbolic link there failing the create or update with `AlreadyExists` naming it, then its value written into it with `FsFileWriteMode::Create`. Two writers of one collection given distinct bytes never share a temporary file, and none writes through a link another planted. A missing collection directory SHALL be created when that creation fails with `NotFound`, and the creation asked again. Every value is staged before the first rename; a failure but an interruption SHALL remove every temporary file written and not renamed yet. Neither listing takes a stray temporary metadata file for an item or a metadata file: its extension is `.tmp`, and a collection listing reads the metadata files by their names.

#### Scenario: A stored item

- GIVEN an item stored into a collection
- WHEN the store completes
- THEN `<id>.<ext>.<random>.tmp` was created empty, the bytes written into it, and it was renamed onto `<id>.<ext>`

#### Scenario: Two stores of one id at once

- GIVEN two stores of the id alice in flight in one collection, given distinct random bytes
- WHEN both stage their bytes
- THEN each wrote a temporary file of its own, and each rename publishes one whole item

#### Scenario: A temporary file already there

- GIVEN a file another writer left at the temporary name a store is given
- WHEN the store runs
- THEN it fails with `AlreadyExists` naming that file, which keeps its bytes, and no item is published

#### Scenario: A copied item

- GIVEN an item copied into another collection
- WHEN the copy completes
- THEN `<id>.<ext>.<random>.tmp` was created empty in the target, the bytes copied over it, and it was renamed onto `<id>.<ext>`, leaving no `.tmp` file behind

#### Scenario: A copy onto an item that already exists

- GIVEN a target collection already holding an item under the same id
- WHEN a copy replaces it and dies partway through
- THEN the item under that name is still the one that was there, whole

#### Scenario: A rename that fails

- GIVEN a store whose final name is a directory that is not empty
- WHEN its rename fails
- THEN the store fails with the rename's error and its temporary file is gone

#### Scenario: A created collection carrying metadata

- GIVEN a collection created with a display name
- WHEN the create completes
- THEN the display name was written to `displayname.<random>.tmp`, created empty first, and renamed onto the metadata file name

#### Scenario: Two updates of one collection at once

- GIVEN an update of a collection's display name that staged its value
- WHEN another update of the same display name runs to completion before the first renames
- THEN both succeed, each through a temporary file of its own, the first one's value is published last, and no temporary file is left

#### Scenario: A symbolic link at a temporary metadata name

- GIVEN a symbolic link to an item at the temporary name an update of the display name is given
- WHEN the update runs
- THEN it fails with `AlreadyExists` naming the link, and the item keeps its bytes

### Requirement: A store can be conditional

A store SHALL replace an item already stored under its id unless told otherwise. Told to store only if absent, it SHALL fail when the final name holds a regular file. Told to store only if unchanged, it SHALL fail when the stat of the final name differs from the one the caller hands in, a missing file or one that is no regular file included. The stat of an item is the one a listing or a read by id returned, taken before the bytes were read.

An id the store mints is new: whatever the mode, the store SHALL stat the final name of a minted id before the rename, and fail with `AlreadyExists` naming it when anything is there, symbolic links followed. The rename of the filesystem group replaces its target and none refuses to, so this probe is what keeps bytes reused from an earlier store from replacing the item it minted.

The condition SHALL be checked after the bytes are staged, right before the rename, and a refused store SHALL remove its temporary file; a removal failing but for an interruption is logged, and the store still fails with its refusal. The check is not atomic: the format has no lock, so a writer slipping in between the stat and the rename is not seen.

#### Scenario: Another writer got in first

- GIVEN an item read with its stat, then rewritten by another program
- WHEN the first reader stores its edit under the condition of that stat
- THEN the store fails as changed, the other program's bytes are still there and no temporary file is left

#### Scenario: A create-only store over an existing item

- GIVEN a collection holding the item alice
- WHEN alice is stored again only if absent
- THEN the store fails as existing and the item is untouched

### Requirement: Removing what is already absent is a success

A coroutine removing a file in passing SHALL be satisfied by its absence: a metadata file a collection update clears, a temporary file it discards, an item file gone between its lookup and its removal. Removing such a path that does not exist SHALL NOT fail.

A caller deleting a collection or an item that is not there SHALL get a failure, as 0.3.0 did: a collection delete of a missing directory fails with `NotFound` naming it, and an item delete of an id no file holds fails its lookup.

Narrowed from "Removing a path that does not exist SHALL NOT fail": 0.3.0 failed both deletes already (`remove_dir_all` of a missing directory, the lookup of a missing item), and a caller asking for a named collection or item to go learns it was not there.

#### Scenario: A cleared metadata file already gone

- GIVEN a collection with no description file
- WHEN it is updated with no description
- THEN the update succeeds

#### Scenario: Deleting a missing item

- GIVEN a collection holding no item alice
- WHEN alice is deleted
- THEN the delete fails with a lookup error

## REMOVED Requirements

Capability: replies.

### Requirement: A reply that does not answer the request is an error

Removed: a coroutine is an `async fn`, and a reply of another kind than its request cannot reach it, io-free's driver panicking first ("Misuse panics, never corrupts" in io-free's spec); random bytes are a `VdirRandom` of fixed-size arrays given before the call, so no random reply can be short.

### Requirement: What the driver could not serve is left out of the reply

Removed: every request names one path and its reply is a `Result` over `FsError`, so nothing is left out of a reply; what a failure means is the ADDED "A failed request is no empty answer" and each coroutine's documentation.
