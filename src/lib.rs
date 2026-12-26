#![no_std]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! # io-vdir
//!
//! I/O-free Vdir coroutines: every operation on a [vdir] tree is a plain
//! `async fn` over [io-free](io_free) that asks the filesystem requests
//! it needs (create this directory, read that file, rename it), one path
//! per request, instead of performing them itself. The application owns
//! the syscalls: its catalogue (`app!`) answers the requests, whatever
//! the runtime (blocking or async). The crate ships no
//! client building its own host.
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
//! (`client` feature) carries the [`client::VdirRun`] and
//! [`client::VdirRunAsync`] commands, io-free's runners extended with
//! every operation, and their error in [`client::error`]. The optional
//! `pim` module (`pim` feature) serves io-pim's contact capabilities on a
//! tree, and with the `ical` feature its calendar ones.
//!
//! ## The coroutine contract
//!
//! Every coroutine is an `async fn` taking an [`Io`](io_free::io::Io)
//! token over any vocabulary holding the requests of
//! [`coroutine::VdirIo`]: an application's catalogue holding a filesystem
//! module, or io-fs's own [`Fs`](io_fs::Fs) group in tests. The
//! random bytes a store or a copy names its files after are given to the
//! coroutine before it runs, as an [`item::VdirRandom`], which
//! [`item::VdirRandom::draw`] asks of the host: the operations keep no
//! state, ask no randomness and carry no target-specific code.
//!
//! ## Naming
//!
//! Coroutines follow the Vdir-Target-Verb scheme
//! ([`item::store::vdir_item_store`],
//! [`collection::list::vdir_collection_list`]) with Error and Output
//! companions; each command of the runners bears the name of the
//! coroutine it runs ([`client::VdirRun::vdir_item_store`]).
//!
//! ## Features
//!
//! The I/O-free coroutines are always present and need no feature. The
//! `client` feature adds the commands, `no_std` still. The `serde`
//! feature derives (de)serialization on the public handles. The `pim`
//! feature, off by default and implying `client`, adds the `pim` module
//! with io-pim, `no_std` too, for the contacts; the `ical` one, implying
//! `pim`, adds the calendars to it with ical-rs.
//!
//! ## Encoding
//!
//! Items are opaque bytes at every level: io-vdir never parses them,
//! leaving the choice of vCard or iCalendar parser to the caller. The
//! `ical` feature alone parses an iCalendar, to tell the kind it holds.
//!
//! [vdir]: https://vdirsyncer.pimutils.org/en/stable/vdir.html

#[macro_use]
extern crate alloc;

#[cfg(feature = "client")]
#[cfg_attr(docsrs, doc(cfg(feature = "client")))]
pub mod client;
pub mod collection;
pub mod coroutine;
pub mod item;
pub mod path;
#[cfg(feature = "pim")]
#[cfg_attr(docsrs, doc(cfg(feature = "pim")))]
pub mod pim;
