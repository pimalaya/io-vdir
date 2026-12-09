---
cairn: spec
capability: writes
status: current
---

# Writing into a vdir

How bytes reach a collection: what a reader may observe while a write is in flight, and what a write means when the caller only fills part of what it hands over.

### Requirement: A write is staged and renamed

Every file entering a vdir SHALL be written to a temporary sibling carrying the `.tmp` extension and renamed onto its final name: an item written from a caller's bytes, an item copied from another collection, and a metadata file written by a collection create or update alike. A reader listing the collection SHALL never observe a name it recognises as an item or a metadata file until every byte behind that name is there. The vdir format asks for exactly this, since it has no other way to keep a reader from seeing half a file.

The temporary name of an item SHALL be built from the `tmp` bytes of the `VdirRandom` the operation is given, `<id>.<ext>.<random>.tmp`, so two writers of one id given distinct bytes never share a temporary file. The temporary item file SHALL first be created empty with `FsFileWriteMode::CreateNew`, a file there failing the operation with `AlreadyExists` naming it, so a write never replaces a file it did not create; then a store SHALL write its bytes into it with `FsFileWriteMode::Create`, handed to the host without a copy, and a copy SHALL copy the source over it. A write, a copy, a flush of the temporary file or a rename failing but for an interruption SHALL remove the temporary file, the operation failing with that error. A store into a collection whose directory is missing SHALL create it, with its missing parents, only after the creation of its empty file failed with `NotFound`, then create that file again; a copy into a missing collection fails. A writer that dies leaves its own temporary file behind, which no later write reuses or removes.

The temporary name of a metadata file SHALL be built from the same `tmp` bytes, `<name>.<random>.tmp` (`displayname.<random>.tmp`, `description.<random>.tmp`, `color.<random>.tmp`), and staged as an item is: created empty with `FsFileWriteMode::CreateNew`, a file or a symbolic link there failing the create or update with `AlreadyExists` naming it, then its value written into it with `FsFileWriteMode::Create`. Two writers of one collection given distinct bytes never share a temporary file, and none writes through a link another planted. A missing collection directory SHALL be created when that creation fails with `NotFound`, and the creation asked again. Every value is staged before the first rename; a failure but an interruption SHALL remove every temporary file written and not renamed yet. Neither listing takes a stray temporary metadata file for an item or a metadata file: its extension is `.tmp`, and a collection listing reads the metadata files by their names.

#### Scenario: A stored item

- GIVEN an item stored into a collection
- WHEN the store completes
- THEN `<id>.<ext>.<random>.tmp` was created empty, the bytes written into it and flushed, and it was renamed onto `<id>.<ext>`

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
- THEN `<id>.<ext>.<random>.tmp` was created empty in the target, the bytes copied over it and flushed, and it was renamed onto `<id>.<ext>`, leaving no `.tmp` file behind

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

### Requirement: A write reported done is flushed to stable storage

A store, a copy, and a collection create or update writing a metadata file SHALL ask the host to flush each temporary file (`FsFileSync`) after its bytes are in and before its rename, and to flush the collection directory it was renamed into (`FsDirSync`) after the rename. A write reported done then survives a power cut, where staging alone covers a dying process: without the flushes the rename may reach the disk before the bytes behind it, and an empty item stands where a good one was. `VdirIo` SHALL hold both requests, and the coroutines SHALL always ask them: skipping is the host's choice.

A store SHALL flush its temporary file before the probe of the final name, when it makes one, so the window between the probe and the rename is not widened by a flush: a store with nothing to probe is five requests, the creation, the write, the file flush, the rename and the directory flush. A copy is the same after its lookup, with `FsFileCopy` in place of the write, flushing the target collection. A collection create or update SHALL flush each temporary metadata file right after its write, rename them all, then flush the collection directory once; writing no value, it asks no flush.

A flush of a temporary file failing but for an interruption SHALL remove that file, and in a create or an update every other temporary file written and not renamed yet, the operation failing with the flush's error naming the temporary file. A flush of the directory failing SHALL fail the operation naming the directory: every rename is done by then, so the item or the metadata files are in place and nothing is left to remove.

An operation writing no byte SHALL ask no flush: a move, a delete, a collection rename or delete, the removal of a cleared metadata file, and the creation of a collection directory, by a create or by a store into a missing collection.

The application's filesystem module SHALL answer both requests; io-free-hosts' `FsHostStd` syncs the file or directory, and where the platform cannot flush a directory, or a read-only file, acknowledges the request as it is. Flushing costs two flushes per item written, which a bulk import or a first synchronisation pays in full. An application MAY name in its catalogue a filesystem module acknowledging both requests without flushing, the coroutines still asking them: writes then run at the speed of the page cache and stay safe against a dying process, and a power cut may lose or truncate what was written shortly before it. Such a module suits an application that can write again what was lost, and no other; the library ships no switch for it.

#### Scenario: A stored item is flushed

- GIVEN an item stored under an id the caller gives, whatever is there
- WHEN the store runs
- THEN the host is asked, in order, to create `<id>.<ext>.<random>.tmp` new and empty, write the item into it, flush it, rename it onto `<id>.<ext>` and flush the collection directory

#### Scenario: A flush that fails

- GIVEN a store whose flush of the temporary file the host fails
- WHEN the store runs
- THEN it fails with the flush's error naming the temporary file, which is removed, and no rename is asked

#### Scenario: Updated metadata is flushed

- GIVEN a collection updated with a display name and a description
- WHEN the update runs
- THEN each temporary file is created, written and flushed in turn, both are renamed, and the collection directory is flushed once

#### Scenario: A bulk import on a module skipping the flushes

- GIVEN a catalogue whose filesystem module acknowledges the flush requests without flushing
- WHEN an item is stored
- THEN the same requests are made and the two flushes are acknowledged without touching the disk

### Requirement: Collection metadata is a desired state, not a patch

A collection update SHALL write the collection it is handed rather than only its non-empty fields. A field carrying a value SHALL be written, and a field left absent or empty SHALL have its metadata file removed, so clearing a description is a write rather than a silent no-op.

#### Scenario: A cleared description

- GIVEN a collection whose description file exists on disk
- WHEN it is updated with no description
- THEN the description file is gone

### Requirement: A move is a single rename

Moving an item into another collection SHALL be one rename from the source path to the destination name, so the item exists at exactly one of the two paths at any instant.

### Requirement: Removing what is already absent is a success

A coroutine removing a file in passing SHALL be satisfied by its absence: a metadata file a collection update clears, a temporary file it discards, an item file gone between its lookup and its removal. Removing such a path that does not exist SHALL NOT fail.

A caller deleting a collection or an item that is not there SHALL get a failure: a collection delete of a missing directory fails with `NotFound` naming it, and an item delete of an id no file holds fails its lookup.

#### Scenario: A cleared metadata file already gone

- GIVEN a collection with no description file
- WHEN it is updated with no description
- THEN the update succeeds

#### Scenario: Deleting a missing item

- GIVEN a collection holding no item alice
- WHEN alice is deleted
- THEN the delete fails with a lookup error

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
