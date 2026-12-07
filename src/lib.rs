#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-vdir
//!
//! I/O-free Vdir coroutines: every operation on a [vdir] tree is a plain
//! `async fn` over [io-free](io_free) that asks the filesystem requests
//! it needs (create this directory, read that file, rename it), one path
//! per request, instead of performing them itself. The caller owns the
//! syscalls and answers the requests with a pump, whatever the runtime
//! (blocking, async, in-memory tests). The `std` feature ships a
//! ready-made blocking client answering them with pimalaya-stream's
//! `FsHost` for callers who just want a working client.
//!
//! ## Layout
//!
//! The source tree mirrors the two Vdir concepts. [`collection`] owns
//! the [`collection::VdirCollection`] handle and one coroutine per
//! directory operation (create, delete, list, rename, update).
//! [`item`] owns the [`item::VdirItem`] handle, its
//! [`item::VdirItemKind`], the [`item::VdirItemEntry`] a listing
//! returns, the [`item::VdirRandom`] bytes a write names its files after
//! and one coroutine per item operation (store, get, list, read, locate,
//! copy, move, delete). [`path`] holds the forward-slash
//! [`path::VdirPath`] newtype shared across both.
//!
//! Code shared across those concepts lives at the crate root:
//! [`coroutine`] holds the [`coroutine::VdirIo`] bound every coroutine
//! runs over, the [`coroutine::VdirFsError`] naming a failed path and the
//! [`coroutine::VdirFileMeta`] stat of an item. The [`client`] module
//! (`client` feature) carries the [`client::VdirClient`] and
//! [`client::VdirClientAsync`] traits spanning every operation, their
//! error in [`client::error`] and their blocking implementation in
//! `client::std` (`std` feature).
//!
//! ## The coroutine contract
//!
//! Every coroutine is an `async fn` taking an [`Io`](io_free::io::Io)
//! token over any vocabulary holding the requests of
//! [`coroutine::VdirIo`]: io-free's own [`Fs`](io_free::fs::Fs), or an
//! application's vocabulary embedding the filesystem group. A host
//! drives it with an io-free [`Pump`](io_free::pump::Pump), answering
//! each request. The random bytes a store or a copy names its files
//! after are given to the coroutine before it runs, as an
//! [`item::VdirRandom`]: the core keeps no state, asks no randomness and
//! carries no target-specific code.
//!
//! ## Naming
//!
//! Coroutines follow the Vdir-Target-Verb scheme
//! ([`item::store::vdir_item_store`],
//! [`collection::list::vdir_collection_list`]) with Error and Output
//! companions; the client trait methods drop the crate prefix
//! ([`client::VdirClient::item_store`]).
//!
//! ## Features
//!
//! The I/O-free coroutines are always present and need no feature. The
//! `client` feature adds the client traits, `no_std` still; the `std`
//! feature adds `VdirClientStd` and [`item::VdirRandom::draw`]. The
//! `serde` feature derives (de)serialization on the public handles.
//!
//! ## Encoding
//!
//! Items are opaque bytes at every level: io-vdir never parses them,
//! leaving the choice of vCard or iCalendar parser to the caller.
//!
//! [vdir]: https://vdirsyncer.pimutils.org/en/stable/vdir.html

#[macro_use]
extern crate alloc;
#[cfg(feature = "std")]
extern crate std;

#[cfg(feature = "client")]
#[cfg_attr(docsrs, doc(cfg(feature = "client")))]
pub mod client;
pub mod collection;
pub mod coroutine;
pub mod item;
pub mod path;
