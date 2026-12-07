//! # Vdir client error
//!
//! [`VdirClientError`], the error of every client operation: the error of
//! the coroutine that failed, or of the client's own means.

use core::{error::Error, fmt};

use alloc::boxed::Box;

use crate::{
    collection::{create::*, delete::*, list::*, rename::*, update::*},
    coroutine::VdirFsError,
    item::{copy::*, delete::*, get::*, list::*, locate::*, r#move::*, read::*, store::*},
};

/// Errors returned by the [`VdirClient`] and [`VdirClientAsync`]
/// operations.
///
/// [`VdirClient`]: crate::client::VdirClient
/// [`VdirClientAsync`]: crate::client::VdirClientAsync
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
