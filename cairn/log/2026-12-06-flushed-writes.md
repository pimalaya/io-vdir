---
cairn: log
change: flushed-writes
landed: 2026-12-06
---

# A write reported done is flushed to stable storage

A fix from the coroutine-v2 audit of 2026-12-06. io-vdir never asked the filesystem to flush: a store, a copy and the metadata files of a collection create or update were written to a temporary file and renamed, which covers a dying process and not a power cut, where the rename may reach the disk before the bytes behind it and leave an empty item where a good one was. `VdirIo` did not hold io-free's `FsFileSync` and `FsDirSync`. The owner ruled the same day that io-vdir flushes, with an option to skip as io-maildir has.

- `VdirIo` gains `Yields<FsFileSync>` and `Yields<FsDirSync>`.
- A store asks the creation, the write, the file flush, the probe of the final name when it has one to make, the rename and the directory flush. The flush sits before the probe so the window between the probe and the rename is no wider than it was, at the cost of a flush spent on a store the probe then refuses.
- A copy asks the creation, the copy, the file flush, the rename and the flush of the target collection.
- A collection create or update flushes each temporary metadata file right after its write, renames them all, then flushes the collection directory once. No value written, no flush.
- A file flush failing but for an interruption removes the temporary file (`tmp_sync` in src/coroutine.rs, shaped as `tmp_write`), and a create or an update removes every other one staged. A directory flush failing fails naming the directory: the renames are done, nothing is left to remove, and the item or the metadata files are in place although the operation reports a failure.
- `VdirClientStd` gains the public field `skip_sync`, off by default, named and shaped as `MaildirClientStd::skip_sync`: on, its `run` acknowledges both requests without flushing.

Every consumer inherits the flushes without opting in: two per item written through `VdirClientStd`, one per metadata file plus one per create or update. A host answering the requests itself must answer the two new ones. On 2026-12-06 no repository of the family does: cardamum, calendula, journal and unfog are on the released 0.3 (0.2 for journal), whose blocking client ran the syscalls itself, and no vocabulary lists io-vdir's requests one by one.

Left as it was, and why:

- Operations writing no byte ask no flush: an item move (one rename), an item delete, a collection rename or delete, the removal of a cleared metadata file. io-maildir flushes the source and the target directories after its move; whether a Vdir move should is the owner's call.
- A collection directory a create makes, or a store into a missing collection, is flushed itself once a file is renamed into it; its own entry in its parent is not. A power cut right after may lose a collection created a moment before, with what was stored in it.
- Whether a copy or a move replaces or refuses an item already under the id is another finding of the same audit.

On testing: the scripted host of src/coroutine/script.rs learnt the two requests first, then the tests were written and run against the old code, where 25 failed with `expected FileSync(..), got Rename(..)` (or `got Meta(..)` for a conditional store): the order of a store, a copy and a metadata write, a failed and an interrupted file flush, a failed directory flush. The two tests of `skip_sync` in tests/integration.rs did not compile before the field existed; they run on a real filesystem, a flush of a missing path failing with the option off and acknowledged with it on, and a create, a store and a copy completing both ways.

Capabilities moved: writes, client.
