//! # Vdir client error
//!
//! [`VdirClientError`], the error of every client operation: the error of
//! the coroutine that failed, or of the client's own means.

use core::{error::Error, fmt};

use io_random::RandomError;

use crate::{
    collection::{create::*, delete::*, list::*, rename::*, update::*},
    item::{copy::*, delete::*, get::*, list::*, locate::*, r#move::*, read::*, store::*},
};

/// Errors returned by the [`VdirRun`] and [`VdirRunAsync`] commands.
///
/// [`VdirRun`]: crate::client::VdirRun
/// [`VdirRunAsync`]: crate::client::VdirRunAsync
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
    /// The random bytes of a new file name could not be drawn.
    Random(RandomError),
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
            Self::Random(_) => None,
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
            Self::Random(err) => Some(err),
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

impl From<RandomError> for VdirClientError {
    fn from(err: RandomError) -> Self {
        Self::Random(err)
    }
}

#[cfg(test)]
mod tests {
    use core::error::Error;

    use alloc::string::ToString;

    use io_fs::FsError;
    use io_random::RandomError;

    use crate::{
        client::error::VdirClientError, coroutine::VdirFsError, item::read::VdirItemReadError,
    };

    /// Each message of a chain says its own level once: a forwarding
    /// variant reads as the error it wraps, a filesystem error names its
    /// path and leaves its cause to `source`.
    #[test]
    fn an_error_chain_says_each_level_once() {
        let fs = VdirFsError::new("/root/a.vcf".to_string(), FsError::NotFound);
        let err = VdirClientError::ItemRead(VdirItemReadError::Fs(fs));
        assert_eq!(
            err.to_string(),
            "Vdir filesystem request on /root/a.vcf failed"
        );
        let source = err.source().unwrap();
        assert_eq!(source.to_string(), "Path not found");
        assert!(source.source().is_none());

        let err = VdirClientError::Random(RandomError::Unavailable);
        assert_eq!(
            err.to_string(),
            "Failed to gather randomness for new file names"
        );
        assert_eq!(
            err.source().unwrap().to_string(),
            "No secure source of random bytes on the host"
        );
    }
}
