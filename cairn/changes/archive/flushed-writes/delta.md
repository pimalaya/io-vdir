---
cairn: delta
change: flushed-writes
---

## ADDED Requirements

### Requirement: A write reported done is flushed to stable storage

(writes) A store, a copy, and a collection create or update writing a metadata file SHALL ask the host to flush each temporary file (`FsFileSync`) after its bytes are in and before its rename, and to flush the collection directory it was renamed into (`FsDirSync`) after the rename. A write reported done then survives a power cut, where staging alone covers a dying process: without the flushes the rename may reach the disk before the bytes behind it, and an empty item stands where a good one was. `VdirIo` SHALL hold both requests, and the coroutines SHALL always ask them: skipping is the host's choice.

A store SHALL flush its temporary file before the probe of the final name, when it makes one, so the window between the probe and the rename is not widened by a flush: a store with nothing to probe is five requests, the creation, the write, the file flush, the rename and the directory flush. A copy is the same after its lookup, with `FsFileCopy` in place of the write, flushing the target collection. A collection create or update SHALL flush each temporary metadata file right after its write, rename them all, then flush the collection directory once; writing no value, it asks no flush.

A flush of a temporary file failing but for an interruption SHALL remove that file, and in a create or an update every other temporary file written and not renamed yet, the operation failing with the flush's error naming the temporary file. A flush of the directory failing SHALL fail the operation naming the directory: every rename is done by then, so the item or the metadata files are in place and nothing is left to remove.

An operation writing no byte SHALL ask no flush: a move, a delete, a collection rename or delete, the removal of a cleared metadata file, and the creation of a collection directory, by a create or by a store into a missing collection.

`VdirClientStd` SHALL answer both requests with a sync of the file or directory, as pimalaya-stream's `FsHost` does; where the platform cannot flush a directory, or a read-only file, the request is acknowledged as it is. Flushing is the default and costs two flushes per item written, which a bulk import or a first synchronisation pays in full. With `VdirClientStd::skip_sync` set, the client SHALL acknowledge both requests without flushing, the coroutines still asking them: writes then run at the speed of the page cache and stay safe against a dying process, and a power cut may lose or truncate what was written shortly before it. The option suits a caller that can write again what was lost, and no other.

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

#### Scenario: A bulk import with skip_sync

- GIVEN a client whose `skip_sync` is set
- WHEN an item is stored
- THEN the same requests are made and the two flushes are acknowledged without touching the disk

## MODIFIED Requirements

### Requirement: A write is staged and renamed

(writes) In its second paragraph, "A write, a copy or a rename failing but for an interruption SHALL remove the temporary file" becomes "A write, a copy, a flush of the temporary file or a rename failing but for an interruption SHALL remove the temporary file". The scenarios "A stored item" and "A copied item" name the flush between the bytes and the rename.

### Requirement: The client traits carry every operation

(client) `VdirClientStd` answers every request with pimalaya-stream's `FsHost` but the two flush requests when its `skip_sync` is set, which it acknowledges without flushing.

## REMOVED Requirements
