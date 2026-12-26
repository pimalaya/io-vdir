---
cairn: spec
capability: listing
status: current
---

# Listing and reading items

How the items of a collection are enumerated and how their bytes are loaded.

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

`vdir_item_list_read` and `vdir_item_read` (coroutines and commands alike) SHALL fail, naming the path and the error, when a listed entry cannot be read. A caller that compares listings takes a missing item for a deleted one, so a listing that aborts is safe and one that silently shrinks is not. An entry whose file no longer exists when it is read was deleted since the listing: it is gone, and SHALL be left out without failing.

`vdir_item_list_read_readable` and `vdir_item_read_readable` SHALL instead return the items they could read together with every entry they could not and the error its read failed with, the vanished ones included, so the caller holds both. Every other operation reading a file (a metadata file of a listed collection, an item by id) SHALL fail on a file it cannot read, naming its path.

#### Scenario: An item without read permission

- GIVEN a collection holding alice and bob, alice's file not readable
- WHEN it is listed with `item_list_read`
- THEN the listing fails naming alice's path and the permission error
- AND `item_list_read_readable` returns bob beside the entry of alice and that error

#### Scenario: An item removed after the listing

- GIVEN the entries of a listing, one of whose files was removed since
- WHEN they are read with `item_read`
- THEN the other items are returned and no error is raised

### Requirement: A name no request reaches is no collection
The host gives a name that is not UTF-8 with U+FFFD in place of the bytes it lost, which names no entry. A collection listing SHALL stat each directory whose name holds that character, and leave out, with a debug log, the one no directory answers for, only an interruption failing it; a directory really named with it is listed. An item listing SHALL do the same by the stat it asks of every item.

#### Scenario: A directory whose name is not UTF-8
- GIVEN a root holding `work` and a directory named by the bytes `bk\xe9`
- WHEN the collections are listed
- THEN `work` alone is

### Requirement: A collection path that is no directory fails its listing

An item listing of a collection path, and a collection listing of a root, SHALL list nothing when nothing is there, and SHALL fail with `NotDir` naming the path when something else than a directory is there, symbolic links followed. A directory read finding no directory fails with `FsError::NotFound` either way, so only then SHALL the path be stat'd to tell the two apart; a stat failing for another reason than a missing path fails the listing naming it.

#### Scenario: A collection path that is a regular file

- GIVEN a regular file at the path of a collection
- WHEN its items are listed, or listed and read
- THEN the listing fails with `VdirItemListError::NotDir` naming that path
