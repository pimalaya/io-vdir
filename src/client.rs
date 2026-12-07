//! # Vdir client surfaces
//!
//! The client traits [`VdirClient`] and [`VdirClientAsync`]: implement
//! `run`, pumping a coroutine on your filesystem, plus the root and the
//! random bytes, and inherit every operation.
//!
//! Their error lives in [`error`]; `std::VdirClientStd` (`std` feature)
//! implements them on pimalaya-stream's `FsHost`.
//!
//! The traits need no `std`: an application answering the filesystem
//! its own way (an Android storage bridge, an in-memory test double)
//! builds them with the `client` feature alone.

pub mod error;
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub mod std;

use core::future::Future;

use alloc::{collections::BTreeSet, vec::Vec};

use io_free::{fs::Fs, io::Io};

use crate::{
    client::error::VdirClientError,
    collection::{VdirCollection, create::*, delete::*, list::*, rename::*, update::*},
    item::{
        VdirItem, VdirItemEntry, VdirItemKind, VdirRandom, copy::*, delete::*, get::*, list::*,
        locate::*, r#move::*, read::*, store::*,
    },
    path::VdirPath,
};

/// The vocabulary token every client operation runs with.
pub const IO: Io<Fs> = Io::new();

/// Emits the [`VdirClient`] and [`VdirClientAsync`] operation surfaces
/// from a single list of delegations.
///
/// Both traits carry the same one-line bodies, differing only in whether
/// they hand back a value or a future. Writing them twice is how two
/// implementations of one thing drift apart, so the list is written once
/// and expanded twice.
///
/// The invocation opens with `|root|`, the name its coroutine expressions
/// give the root: each generated body binds it to a clone of
/// `self.root()` first, hygiene keeping the expressions from naming
/// `self` themselves. An operation that may write a file of its
/// own is marked `[random]` after its output type, which binds that name
/// to the bytes `self.random()` draws, a failed draw failing the
/// operation before it runs.
macro_rules! vdir_client_methods {
    (
        |$root:ident|
        $(
            $(#[$meta:meta])*
            fn $name:ident($($arg:ident: $ty:ty),* $(,)?) -> $out:ty $([$random:ident])? {
                $coroutine:expr
            }
        )*
    ) => {
        /// Blocking Vdir operation surface: implement [`run`], [`root`]
        /// and [`random`], and inherit every operation.
        ///
        /// `VdirClientStd` (`std` feature) implements it over
        /// pimalaya-stream's `FsHost`; a caller whose filesystem is its
        /// own (a JNI storage bridge, an in-memory test double)
        /// implements the same three methods and gets the rest.
        ///
        /// The operations are coroutines over io-free's [`Fs`]
        /// vocabulary, collections listed under the root [`root`] gives
        /// and, for an operation that may write a file of its own,
        /// with the bytes [`random`] draws.
        ///
        /// [`run`] takes any future, as io-free pumps them: a coroutine of
        /// another vocabulary, or a future that is no coroutine at all,
        /// compiles and panics at its first resume. The operations below
        /// run over [`Fs`] only.
        ///
        /// The trait is not dyn-compatible, because [`run`] is generic.
        ///
        /// [`run`]: Self::run
        /// [`root`]: Self::root
        /// [`random`]: Self::random
        pub trait VdirClient {
            /// Runs a coroutine to completion, answering its filesystem
            /// requests.
            fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, VdirClientError>
            where
                F: Future<Output = Result<T, E>>,
                VdirClientError: From<E>;

            /// The root the collections are listed under.
            fn root(&self) -> &VdirPath;

            /// Draws the random bytes of the next file names.
            ///
            /// Each call must give fresh bytes: an operation given the
            /// bytes of an earlier one names the files of that one, and
            /// fails, a store minting its id finding the item minted
            /// first and a write finding a temporary file still there.
            fn random(&mut self) -> Result<VdirRandom, VdirClientError>;

            $(
                $(#[$meta])*
                fn $name(&mut self, $($arg: $ty),*) -> Result<$out, VdirClientError> {
                    #[allow(unused_variables)]
                    let $root = self.root().clone();
                    $(let $random = self.random()?;)?
                    self.run($coroutine)
                }
            )*
        }

        /// Async Vdir operation surface: implement [`run`], [`root`] and
        /// [`random`], and inherit every operation.
        ///
        /// The twin of [`VdirClient`] for a caller whose filesystem
        /// answers asynchronously; the same coroutines run, only `run`
        /// awaits instead of blocking. [`run`] takes any future, and
        /// panics at its first resume on one of another vocabulary.
        ///
        /// The `Send` bounds keep every operation spawnable: a plain
        /// `async fn` in a trait cannot promise that the future it returns
        /// is `Send`, so the return types are spelled out as
        /// `impl Future<..> + Send`, with `Send` as a supertrait so
        /// `&mut Self` carries through. [`VdirClient`] carries no such
        /// bound: a blocking call returns a value, and requiring `Send`
        /// there would exclude a client built on a thread-affine handle.
        ///
        /// [`run`]: Self::run
        /// [`root`]: Self::root
        /// [`random`]: Self::random
        pub trait VdirClientAsync: Send {
            /// Runs a coroutine to completion, answering its filesystem
            /// requests.
            fn run<F, T, E>(
                &mut self,
                coroutine: F,
            ) -> impl Future<Output = Result<T, VdirClientError>> + Send
            where
                F: Future<Output = Result<T, E>> + Send,
                T: Send,
                E: Send,
                VdirClientError: From<E>;

            /// The root the collections are listed under.
            fn root(&self) -> &VdirPath;

            /// Draws the random bytes of the next file names.
            ///
            /// Each call must give fresh bytes: an operation given the
            /// bytes of an earlier one names the files of that one, and
            /// fails, a store minting its id finding the item minted
            /// first and a write finding a temporary file still there.
            fn random(&mut self) -> Result<VdirRandom, VdirClientError>;

            $(
                $(#[$meta])*
                fn $name(
                    &mut self,
                    $($arg: $ty),*
                ) -> impl Future<Output = Result<$out, VdirClientError>> + Send {
                    #[allow(unused_variables)]
                    let $root = self.root().clone();
                    $(let $random = self.random();)?
                    async move {
                        $(let $random = $random?;)?
                        self.run($coroutine).await
                    }
                }
            )*
        }
    };
}

vdir_client_methods! {
    |root|

    /// Creates the directory of `collection` and writes its metadata
    /// files.
    fn collection_create(collection: &VdirCollection) -> () [random] {
        vdir_collection_create(IO, collection, &random)
    }

    /// Removes the collection at `path` with everything inside.
    fn collection_delete(path: &VdirPath) -> () {
        vdir_collection_delete(IO, path)
    }

    /// Lists every collection directly under the root, metadata loaded.
    fn collection_list() -> BTreeSet<VdirCollection> {
        vdir_collection_list(IO, &root)
    }

    /// Renames the collection at `path` to `name`, keeping its parent.
    fn collection_rename(path: &VdirPath, name: &str) -> () {
        vdir_collection_rename(IO, path, name)
    }

    /// Writes the metadata of `collection` as a desired state.
    fn collection_update(collection: &VdirCollection) -> () [random] {
        vdir_collection_update(IO, collection, &random)
    }

    /// Finds the file of the item `id` inside `collection`.
    fn item_locate(collection: &VdirPath, id: &str) -> VdirItemLocateOutput {
        vdir_item_locate(IO, collection, id)
    }

    /// Locates the item `id` in `collection` and reads it.
    fn item_get(collection: &VdirPath, id: &str) -> VdirItem {
        vdir_item_get(IO, collection, id)
    }

    /// Names every `.vcf` and `.ics` item of `collection` with its stat,
    /// bytes left unread.
    fn item_list(collection: &VdirPath) -> BTreeSet<VdirItemEntry> {
        vdir_item_list(IO, collection)
    }

    /// Lists then reads every item of `collection`: one item that cannot
    /// be read fails the listing, a vanished one is left out.
    fn item_list_read(collection: &VdirPath) -> BTreeSet<VdirItem> {
        vdir_item_list_read(IO, collection)
    }

    /// Lists then reads every item of `collection`, returning the items
    /// that can be read beside the entries that cannot, with the error
    /// each read failed with.
    fn item_list_read_readable(collection: &VdirPath) -> VdirItemReadOutput {
        vdir_item_list_read_readable(IO, collection)
    }

    /// Reads the bytes of `entries`: an entry that cannot be read fails
    /// the batch, one whose file is gone since the listing is left out.
    fn item_read(entries: &[VdirItemEntry]) -> BTreeSet<VdirItem> {
        vdir_item_read(IO, entries)
    }

    /// Reads the bytes of `entries`, returning the items beside the
    /// entries that cannot be read, with the error each read failed
    /// with.
    fn item_read_readable(entries: &[VdirItemEntry]) -> VdirItemReadOutput {
        vdir_item_read_readable(IO, entries)
    }

    /// Writes `contents` as an item of `kind` under `collection`, as
    /// `mode` says, minting a UUIDv4 id when `id` is `None`.
    fn item_store(
        collection: &VdirPath,
        id: Option<&str>,
        kind: VdirItemKind,
        contents: Vec<u8>,
        mode: VdirItemStoreMode,
    ) -> VdirItemStoreOutput [random] {
        vdir_item_store(IO, collection, id, kind, contents, mode, &random)
    }

    /// Copies the item `id` from `source` into `target`.
    fn item_copy(source: &VdirPath, target: &VdirPath, id: &str) -> () [random] {
        vdir_item_copy(IO, source, target, id, &random)
    }

    /// Moves the item `id` from `source` into `target`.
    fn item_move(source: &VdirPath, target: &VdirPath, id: &str) -> () {
        vdir_item_move(IO, source, target, id)
    }

    /// Removes the item `id` from `collection`.
    fn item_delete(collection: &VdirPath, id: &str) -> () {
        vdir_item_delete(IO, collection, id)
    }
}
