---
cairn: spec
capability: client
status: current
---

# Coroutines and clients

How a vdir operation runs: a coroutine over io-free's filesystem group, given its randomness, and the client traits that drive it.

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

`VdirClient` and `VdirClientAsync` SHALL carry every operation as a default method running one coroutine over io-free's `Fs` vocabulary through `run`, collections listed under the root `root` gives, drawing random bytes through `random` only for the operations that may write a file of their own (item store and copy, collection create and update). Both traits and `VdirClientError` SHALL build with the `client` feature alone, without `std`, getrandom or pimalaya-stream. `VdirClientStd`, under `std`, SHALL answer every request with pimalaya-stream's `FsHost` and draw the bytes with `VdirRandom::draw`; with its `skip_sync` set it SHALL acknowledge the two flush requests itself, without flushing (see the writes capability). The traits SHALL live in `client`, their error in `client::error` and the blocking client in `client::std`, with no re-export.

#### Scenario: A client of its own

- GIVEN a client implementing `run`, `root` and `random` over a host of its own
- WHEN it lists collections, moves and deletes an item, renames and deletes a collection, then stores an item without an id, copies one, creates and updates a collection
- THEN only the store, the copy, the create and the update draw random bytes, and the stored item is named after them

### Requirement: Each error says its own level

Every error SHALL be written by hand, with no derive crate, and its message SHALL describe its own level only: an error it wraps SHALL be its `source` and never part of its message. `VdirFsError` SHALL read `Vdir filesystem request on <path> failed`, its `FsError` as its source. `VdirClientError::Random` SHALL read `Failed to gather randomness for new file names`, the drawing error as its source. A variant forwarding another error SHALL read as that error and give its source. The variants of `VdirClientError` SHALL be named after the operation they wrap, Target_Verb without the crate prefix (`CollectionCreate`, `ItemStore`).

#### Scenario: A read failing on a missing file

- GIVEN an item read whose request on `/root/a.vcf` the host fails with `NotFound`
- WHEN the client returns `ItemRead(VdirItemReadError::Fs(_))`
- THEN its message is `Vdir filesystem request on /root/a.vcf failed`, its source reads `Path not found`, and nothing below it
