# Architecture

The crate is an I/O-free implementation of the [Vdir storage format](https://vdirsyncer.pimutils.org/en/stable/vdir.html): a directory tree where each collection is a directory and each item is a vCard or iCalendar file inside it. The logic never touches the filesystem itself; it asks for the operations to perform and lets a caller run them.

## Coroutine core

Every operation is a plain `async fn` over [io-free](https://github.com/pimalaya/io-free), bounded by `coroutine::VdirIo`: the requests of io-free's filesystem group it asks, one path per request (`FsPathMeta`, `FsDirRead`, `FsFileRead`, `FsFileWrite`, `FsFileSync`, `FsPathRename`, `FsDirSync`, `FsFileCopy`, `FsFileRemove`, `FsDirCreate`, `FsDirRemove`). A host drives it with an io-free pump, answering each request, over io-free's own `Fs` vocabulary or an application's vocabulary embedding the group. A failed request ends the coroutine with a `coroutine::VdirFsError` naming the path, unless the coroutine gives that failure a meaning of its own (a missing collection lists nothing, a missing metadata file gives no value, a file already gone is removed); an interruption always ends it.

The item copy, move, get and delete coroutines await the locate coroutine, its errors wrapped in their own `Locate` variant.

The core is no_std and allocation-only, and asks no randomness: the bytes a store, a copy or a collection create or update names its temporary files after, and a store without an id its item, are an `item::VdirRandom` given before the call, so the same bytes give the same names.

## Client traits and standard client

The `client` feature adds `client::VdirClient` and `client::VdirClientAsync`: implement `run` (pump a coroutine against your filesystem), `root` and `random`, and inherit every operation, each one coroutine over io-free's `Fs` vocabulary. Both traits are written once by a macro and stay no_std. Their error is `client::error::VdirClientError`.

The `std` feature adds `client::std::VdirClientStd`, answering every request with pimalaya-stream's `FsHost` and drawing `VdirRandom` from the system entropy source. New item ids are formatted as UUIDv4 strings. Its `skip_sync` field, off by default, acknowledges the two flush requests without flushing, for a bulk import that can write again what a power cut lost.

## On-disk layout

Paths are a forward-slash `path::VdirPath` newtype used on every platform; `std::fs` accepts forward-slash paths on both Unix and Windows, so no boundary conversion is needed. Collections carry optional metadata in marker files (display name, description, color). Items are written atomically: the bytes go to a temporary sibling file first, created new so that no other writer's file is replaced, then a rename swaps them onto the final name, so a reader never observes a half-written file. The temporary file is flushed before the rename and the collection directory after it, so a write reported done survives a power cut; metadata files are written the same way. The same store coroutine handles both create and update.

## Encoding

Items are opaque bytes at every level: io-vdir never parses them, so consumers pick whichever vCard or iCalendar parser they want (for example the in-house vcard-rs and ical-rs) and run it on the item contents. The optional `serde` feature derives (de)serialization on the public handles.
