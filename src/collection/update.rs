//! # Collection update
//!
//! I/O-free coroutine rewriting Vdir collection metadata atomically.
//!
//! Writes each non-empty metadata field (`display_name`,
//! `description`, `color`) to a temporary file named after random
//! bytes, `<name>.<random>.tmp`, flushes it, then renames it onto the
//! canonical name and flushes the collection directory; removes the
//! file of every other field.
//!
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_vdir::{
//!     client::VdirRun,
//!     collection::VdirCollection,
//! };
//!
//! io_free::app! {
//!     fs: io_free_hosts::fs::std;
//!     random: io_free_hosts::random;
//! }
//!
//! let mut app = App::new(&());
//! let mut collection = VdirCollection::from_path("/tmp/vdir/contacts");
//! collection.display_name = Some("Contacts".into());
//!
//! app.vdir_collection_update(&collection).unwrap();
//! # }
//! ```

use core::{error::Error, fmt};

use alloc::vec::Vec;

use io_free::io::Io;

use crate::{
    collection::{COLOR, DESCRIPTION, DISPLAYNAME, VdirCollection, meta_publish},
    coroutine::{VdirFsError, VdirIo, file_remove},
    item::VdirRandom,
};

/// Failure causes of [`vdir_collection_update`].
#[derive(Clone, Debug)]
pub enum VdirCollectionUpdateError {
    /// A filesystem request of the update failed.
    Fs(VdirFsError),
}

impl VdirCollectionUpdateError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirCollectionUpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirCollectionUpdateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirFsError> for VdirCollectionUpdateError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Writes the metadata of `collection` to disk, as a desired state.
///
/// Each non-empty field is written to a temporary file named after
/// `random` and flushed, then every one is renamed into place and the
/// collection directory flushed; the file of a field absent or empty is
/// removed after, a file already gone counting as removed, and asks no
/// flush. A missing collection directory is created before its first
/// metadata file is written. A temporary file already there fails the
/// update with
/// [`FsError::AlreadyExists`](io_free::fs::FsError::AlreadyExists) naming
/// it; a failure past the first temporary file removes those not renamed
/// yet. Each update needs a `random` given to no other operation.
pub async fn vdir_collection_update<V: VdirIo>(
    io: Io<V>,
    collection: &VdirCollection,
    random: &VdirRandom,
) -> Result<(), VdirCollectionUpdateError> {
    let dir = &collection.path;

    let fields = [
        (DISPLAYNAME, &collection.display_name),
        (DESCRIPTION, &collection.description),
        (COLOR, &collection.color),
    ];

    let mut values = Vec::new();
    let mut removals = Vec::new();

    for (name, value) in fields {
        match value.as_deref().filter(|value| !value.is_empty()) {
            Some(value) => values.push((name, value)),
            None => removals.push(dir.join(name)),
        }
    }

    meta_publish(io, dir, &values, random).await?;

    for path in removals {
        file_remove(io, &path).await?;
    }

    Ok(())
}
