//! # Collection create
//!
//! I/O-free coroutine creating a Vdir collection.
//!
//! Creates the collection directory first; then, when the collection
//! carries metadata (`display_name`, `description` or `color`), writes
//! the corresponding marker files.
//!
//! Each marker file lands on a temporary sibling named after random
//! bytes, `<name>.<random>.tmp`, is flushed and renamed into place, as
//! [`vdir_collection_update`] writes them, so a reader scanning the new
//! collection reads a whole value or no file at all. The collection
//! directory is flushed after the renames.
//!
//! [`vdir_collection_update`]: crate::collection::update::vdir_collection_update
//!
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_free::app;
//! use io_vdir::{
//!     client::VdirRun,
//!     collection::VdirCollection,
//! };
//!
//! app! {
//!     fs: io_fs_std;
//!     random: io_random_std;
//! }
//!
//! let mut app = App::new(&());
//! let mut collection = VdirCollection::from_path("/tmp/vdir/contacts");
//! collection.display_name = Some("Contacts".into());
//!
//! app.vdir_collection_create(&collection).unwrap();
//! # }
//! ```

use core::{error::Error, fmt};

use alloc::vec::Vec;

use io_free::io::Io;
use io_fs::FsAsk;

use crate::{
    collection::{COLOR, DESCRIPTION, DISPLAYNAME, VdirCollection, meta_publish},
    coroutine::{VdirFsError, VdirIo, at},
    item::VdirRandom,
};

/// Failure causes of [`vdir_collection_create`].
#[derive(Clone, Debug)]
pub enum VdirCollectionCreateError {
    /// A filesystem request of the creation failed.
    Fs(VdirFsError),
}

impl VdirCollectionCreateError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirCollectionCreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirCollectionCreateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirFsError> for VdirCollectionCreateError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Creates the directory of `collection` and its missing parents, then
/// writes each non-empty metadata field of it to a temporary file named
/// after `random`, flushed, renames them all into place and flushes the
/// directory when it wrote any.
///
/// A collection directory already there is no failure: its metadata
/// files are written over. A temporary file already there fails the
/// creation with
/// [`FsError::AlreadyExists`](io_fs::FsError::AlreadyExists) naming
/// it; a failure past the first temporary file removes those not renamed
/// yet. Each creation needs a `random` given to no other operation.
pub async fn vdir_collection_create<V: VdirIo>(
    io: Io<V>,
    collection: &VdirCollection,
    random: &VdirRandom,
) -> Result<(), VdirCollectionCreateError> {
    let dir = &collection.path;
    io.dir_create(dir.as_str()).await.map_err(at(dir))?;

    let fields = [
        (DISPLAYNAME, &collection.display_name),
        (DESCRIPTION, &collection.description),
        (COLOR, &collection.color),
    ];

    let values: Vec<_> = fields
        .into_iter()
        .filter_map(|(name, value)| Some((name, value.as_deref()?)))
        .filter(|(_, value)| !value.is_empty())
        .collect();

    meta_publish(io, dir, &values, random).await?;
    Ok(())
}
