//! # Vdir client surfaces
//!
//! Two traits and one implementation of them. [`VdirClient`] and
//! [`VdirClientAsync`] carry the operation surface: implement `run`,
//! which pumps a coroutine against your filesystem, plus the root and
//! the random bytes, and inherit every operation. `VdirClientStd` (`std`
//! feature) is the opinionated blocking implementation, answering every
//! request with pimalaya-stream's `FsHost`.
//!
//! The traits need no `std`: an application answering the filesystem
//! its own way (an Android storage bridge, an in-memory test double)
//! builds them with the `client` feature alone.

use core::{error::Error, fmt, future::Future};

use alloc::{boxed::Box, collections::BTreeSet, vec::Vec};

use io_free::{fs::Fs, io::Io};

use crate::{
    collection::{VdirCollection, create::*, delete::*, list::*, rename::*, update::*},
    coroutine::VdirFsError,
    item::{
        VdirItem, VdirItemEntry, VdirItemKind, VdirRandom, copy::*, delete::*, get::*, list::*,
        locate::*, r#move::*, read::*, store::*,
    },
    path::VdirPath,
};

/// Errors returned by the [`VdirClient`] and [`VdirClientAsync`]
/// operations.
#[derive(Debug)]
pub enum VdirClientError {
    /// A collection create coroutine failed.
    CollectionCreate(VdirCollectionCreateError),
    /// A collection delete coroutine failed.
    CollectionDelete(VdirCollectionDeleteError),
    /// A collection list coroutine failed.
    CollectionList(VdirCollectionListError),
    /// A collection rename coroutine failed.
    CollectionRename(VdirCollectionRenameError),
    /// A collection update coroutine failed.
    CollectionUpdate(VdirCollectionUpdateError),
    /// An item locate coroutine failed.
    ItemLocate(VdirItemLocateError),
    /// An item get coroutine failed.
    ItemGet(VdirItemGetError),
    /// An item list coroutine failed, or the read of the items it
    /// listed.
    ItemList(VdirItemListError),
    /// An item read coroutine failed.
    ItemRead(VdirItemReadError),
    /// An item store coroutine failed.
    ItemStore(VdirItemStoreError),
    /// An item copy coroutine failed.
    ItemCopy(VdirItemCopyError),
    /// An item move coroutine failed.
    ItemMove(VdirItemMoveError),
    /// An item delete coroutine failed.
    ItemDelete(VdirItemDeleteError),
    /// A coroutine of the caller's own failed on a filesystem request.
    Fs(VdirFsError),
    /// The random bytes of a new file name could not be drawn.
    Random(Box<dyn Error + Send + Sync>),
    /// The implementation's own means of answering requests failed.
    Transport(Box<dyn Error + Send + Sync>),
}

impl fmt::Display for VdirClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.inner() {
            Some(err) => fmt::Display::fmt(err, f),
            None => f.write_str("Failed to gather randomness for new file names"),
        }
    }
}

impl Error for VdirClientError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Random(err) => Some(&**err),
            _ => self.inner()?.source(),
        }
    }
}

impl VdirClientError {
    /// The error a variant forwards, message and source alike; none for
    /// [`Self::Random`], which says its own message.
    fn inner(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::CollectionCreate(err) => Some(err),
            Self::CollectionDelete(err) => Some(err),
            Self::CollectionList(err) => Some(err),
            Self::CollectionRename(err) => Some(err),
            Self::CollectionUpdate(err) => Some(err),
            Self::ItemLocate(err) => Some(err),
            Self::ItemGet(err) => Some(err),
            Self::ItemList(err) => Some(err),
            Self::ItemRead(err) => Some(err),
            Self::ItemStore(err) => Some(err),
            Self::ItemCopy(err) => Some(err),
            Self::ItemMove(err) => Some(err),
            Self::ItemDelete(err) => Some(err),
            Self::Fs(err) => Some(err),
            Self::Random(_) => None,
            Self::Transport(err) => Some(&**err),
        }
    }
}

impl From<VdirCollectionCreateError> for VdirClientError {
    fn from(err: VdirCollectionCreateError) -> Self {
        Self::CollectionCreate(err)
    }
}

impl From<VdirCollectionDeleteError> for VdirClientError {
    fn from(err: VdirCollectionDeleteError) -> Self {
        Self::CollectionDelete(err)
    }
}

impl From<VdirCollectionListError> for VdirClientError {
    fn from(err: VdirCollectionListError) -> Self {
        Self::CollectionList(err)
    }
}

impl From<VdirCollectionRenameError> for VdirClientError {
    fn from(err: VdirCollectionRenameError) -> Self {
        Self::CollectionRename(err)
    }
}

impl From<VdirCollectionUpdateError> for VdirClientError {
    fn from(err: VdirCollectionUpdateError) -> Self {
        Self::CollectionUpdate(err)
    }
}

impl From<VdirItemLocateError> for VdirClientError {
    fn from(err: VdirItemLocateError) -> Self {
        Self::ItemLocate(err)
    }
}

impl From<VdirItemGetError> for VdirClientError {
    fn from(err: VdirItemGetError) -> Self {
        Self::ItemGet(err)
    }
}

impl From<VdirItemListError> for VdirClientError {
    fn from(err: VdirItemListError) -> Self {
        Self::ItemList(err)
    }
}

impl From<VdirItemReadError> for VdirClientError {
    fn from(err: VdirItemReadError) -> Self {
        Self::ItemRead(err)
    }
}

impl From<VdirItemStoreError> for VdirClientError {
    fn from(err: VdirItemStoreError) -> Self {
        Self::ItemStore(err)
    }
}

impl From<VdirItemCopyError> for VdirClientError {
    fn from(err: VdirItemCopyError) -> Self {
        Self::ItemCopy(err)
    }
}

impl From<VdirItemMoveError> for VdirClientError {
    fn from(err: VdirItemMoveError) -> Self {
        Self::ItemMove(err)
    }
}

impl From<VdirItemDeleteError> for VdirClientError {
    fn from(err: VdirItemDeleteError) -> Self {
        Self::ItemDelete(err)
    }
}

impl From<VdirFsError> for VdirClientError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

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

/// The vocabulary token every client operation runs with.
pub const IO: Io<Fs> = Io::new();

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

/// Std-blocking Vdir client: a root, every request answered with
/// pimalaya-stream's [`FsHost`], random bytes drawn from the system
/// entropy source.
///
/// [`FsHost`]: pimalaya_stream::fs::FsHost
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
#[derive(Debug)]
pub struct VdirClientStd {
    /// The root the collections are listed under.
    pub root: VdirPath,
    /// Acknowledge the sync requests without flushing anything.
    ///
    /// Off by default: a write reported done is on stable storage, at
    /// the cost of a flush of each file written and one of its
    /// collection. On, a bulk import runs at the speed of the page
    /// cache, and a power cut may lose or truncate the items and the
    /// metadata written shortly before it.
    pub skip_sync: bool,
    host: pimalaya_stream::fs::FsHost,
}

#[cfg(feature = "std")]
impl VdirClientStd {
    /// Builds a client rooted at `root`. No filesystem check is
    /// performed at construction time.
    pub fn new(root: impl Into<VdirPath>) -> Self {
        Self {
            root: root.into(),
            skip_sync: false,
            host: Default::default(),
        }
    }
}

#[cfg(feature = "std")]
impl VdirClient for VdirClientStd {
    fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, VdirClientError>
    where
        F: Future<Output = Result<T, E>>,
        VdirClientError: From<E>,
    {
        use core::pin::pin;

        use io_free::{
            buffer::ReadBufferNone,
            fs::{FsOutput, FsYield},
            pump::{Pump, PumpState},
        };

        let coroutine = pin!(coroutine);
        let mut buffer = ReadBufferNone::default();
        let mut pump = Pump::<Fs, _, _>::new(coroutine, &mut buffer);

        let output = loop {
            match pump.resume() {
                PumpState::Complete(output) => break output,
                PumpState::Yielded {
                    request: FsYield::FileSync(_),
                    answer,
                } if self.skip_sync => answer.reply(FsOutput::FileSync(Ok(()))),
                PumpState::Yielded {
                    request: FsYield::DirSync(_),
                    answer,
                } if self.skip_sync => answer.reply(FsOutput::DirSync(Ok(()))),
                PumpState::Yielded { request, answer } => self.host.answer(request, answer),
            }
        };

        Ok(output?)
    }

    fn root(&self) -> &VdirPath {
        &self.root
    }

    fn random(&mut self) -> Result<VdirRandom, VdirClientError> {
        VdirRandom::draw().map_err(|err| VdirClientError::Random(Box::new(err)))
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use io_free::fs::{FsError, FsKind};

    use crate::{
        client::*,
        coroutine::script::{Ask, Reply, host, random},
    };

    /// A client of its own, answering every change done, every directory
    /// empty and every path but alice's item missing, counting the random
    /// bytes it drew.
    struct Own {
        root: VdirPath,
        drawn: u32,
        asks: Vec<Ask>,
    }

    impl VdirClient for Own {
        fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, VdirClientError>
        where
            F: Future<Output = Result<T, E>>,
            VdirClientError: From<E>,
        {
            let run = host(coroutine, |ask| match ask {
                Ask::DirRead(_) => Reply::Entries(Vec::new()),
                Ask::Meta(path) if path.ends_with("/alice.vcf") => Reply::Kind(FsKind::File),
                Ask::Meta(_) => Reply::Fail(FsError::NotFound),
                _ => Reply::Done,
            });
            self.asks.extend(run.asks);
            Ok(run.output?)
        }

        fn root(&self) -> &VdirPath {
            &self.root
        }

        fn random(&mut self) -> Result<VdirRandom, VdirClientError> {
            self.drawn += 1;
            Ok(random())
        }
    }

    #[test]
    fn only_an_operation_writing_a_file_of_its_own_draws_random_bytes() {
        let mut client = Own {
            root: VdirPath::from("root"),
            drawn: 0,
            asks: Vec::new(),
        };

        assert!(client.collection_list().unwrap().is_empty());
        assert_eq!(client.asks, [Ask::dir_read("root")]);

        let contacts = VdirPath::from("root/contacts");
        let work = VdirPath::from("root/work");
        client.item_move(&contacts, &work, "alice").unwrap();
        client.item_delete(&work, "alice").unwrap();
        client.collection_rename(&work, "office").unwrap();
        client.collection_delete(&work).unwrap();
        assert_eq!(client.drawn, 0);

        let kind = VdirItemKind::Vcard;
        let mode = VdirItemStoreMode::Replace;
        let out = client.item_store(&contacts, None, kind, Vec::new(), mode);
        assert_eq!(out.unwrap().id, "cdcdcdcd-cdcd-4dcd-8dcd-cdcdcdcdcdcd");
        assert_eq!(client.drawn, 1);

        client.item_copy(&contacts, &work, "alice").unwrap();
        assert_eq!(client.drawn, 2);

        let mut collection = VdirCollection::from_path(contacts.clone());
        collection.display_name = Some("Contacts".into());
        client.collection_create(&collection).unwrap();
        client.collection_update(&collection).unwrap();
        assert_eq!(client.drawn, 4);
    }

    /// Each message of a chain says its own level once: a forwarding
    /// variant reads as the error it wraps, a filesystem error names its
    /// path and leaves its cause to `source`.
    #[test]
    fn an_error_chain_says_each_level_once() {
        use alloc::{boxed::Box, string::ToString};

        use crate::coroutine::VdirFsError;

        let fs = VdirFsError::new("/root/a.vcf".to_string(), FsError::NotFound);
        let err = VdirClientError::ItemRead(VdirItemReadError::Fs(fs));
        assert_eq!(
            err.to_string(),
            "Vdir filesystem request on /root/a.vcf failed"
        );
        let source = err.source().unwrap();
        assert_eq!(source.to_string(), "Path not found");
        assert!(source.source().is_none());

        let drawn = FsError::PermissionDenied;
        let err = VdirClientError::Random(Box::new(drawn));
        assert_eq!(
            err.to_string(),
            "Failed to gather randomness for new file names"
        );
        assert_eq!(
            err.source().unwrap().to_string(),
            "Permission denied on path"
        );
    }
}
