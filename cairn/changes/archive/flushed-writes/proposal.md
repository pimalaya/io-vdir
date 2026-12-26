---
cairn: change
id: flushed-writes
status: landed
created: 2026-12-06
---

# A write reported done is flushed to stable storage

## Why

io-vdir never asks the filesystem to flush. A store creates a temporary file, writes it and renames it into place; a copy and the metadata files of a collection create or update go the same way. Staging covers a dying process, not a power cut: the rename may reach the disk while the bytes behind it do not, and an empty contact or event then stands where a good one was. `VdirIo` does not even hold io-free's `FsFileSync` and `FsDirSync`, so no host could be asked.

io-maildir flushes the file before its rename and the directory after it, and lets its std client skip the flushes on request. Found by the coroutine-v2 audit of 2026-12-06; the owner ruled the same day that io-vdir flushes, with an option to skip as Maildir has.

## What

Every operation writing a file asks two more requests: `FsFileSync` of the temporary file after its bytes are in and before anything else happens to it, and `FsDirSync` of the collection directory after the rename.

- A store asks, in order, the creation, the write, the file flush, the probe of the final name when it has one to make, the rename and the directory flush. The flush comes before the probe so the window between the probe and the rename stays as narrow as it was.
- A copy asks the creation, the copy, the file flush, the rename and the directory flush of the target.
- A collection create or update flushes each temporary metadata file right after its write, renames them all, then flushes the collection directory once. No value written, no flush.
- A file flush failing but for an interruption removes the temporary file, and in a create or an update every other one staged, as a failed write does; the operation fails with the flush's error naming the temporary file. A directory flush failing fails the operation naming the directory: the rename is done by then, so the item or the metadata file is in place and nothing is left to remove.

`VdirIo` gains `Yields<FsFileSync>` and `Yields<FsDirSync>`. The coroutines always ask; skipping is the host's choice. `VdirClientStd` gains the public field `skip_sync`, off by default, named and shaped as `MaildirClientStd::skip_sync`: on, its `run` acknowledges both requests without flushing.

## What every consumer inherits

This is a behaviour change no consumer opts into: each store, copy and metadata write through `VdirClientStd` now costs a file flush and a directory flush (one file flush per metadata file, one directory flush per create or update), where it cost none. A bulk import or a first synchronisation pays them in full unless it sets `skip_sync`, which suits a caller that can write again what a power cut lost, and no other.

It is also a breaking change for a host answering the requests itself: a vocabulary listing io-vdir's requests one by one must list the two new ones, and a host must answer them (with a flush, or done when it has nothing to flush, as an in-memory double has).

## Out of scope

- Operations that write no byte ask no flush: an item move (one rename), an item delete, a collection rename or delete, the removal of a cleared metadata file, and the creation of a collection directory, by a create or by a store into a missing collection. io-maildir flushes both directories after its move; whether a Vdir move should is left to the owner.
- Whether a copy or a move replaces or refuses an item already under the id: another finding of the same audit.
