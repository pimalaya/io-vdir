//! I/O-free coroutine deleting a Vdir item by its ID.
//!
//! Locates the item file via [`vdir_item_locate`], then removes it.
//!
//! [`vdir_item_locate`]: crate::item::locate::vdir_item_locate
//!
//! # Example
//!
//! ```rust,no_run
//! use io_vdir::{
//!     client::{VdirClient, VdirClientStd},
//!     path::VdirPath,
//! };
//!
//! let mut client = VdirClientStd::new("/tmp/vdir");
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! client.item_delete(&contacts, "alice").unwrap();
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, file_remove},
    item::locate::*,
    path::VdirPath,
};

/// Failure causes of [`vdir_item_delete`].
#[derive(Clone, Debug)]
pub enum VdirItemDeleteError {
    /// The inner locate coroutine failed.
    Locate(VdirItemLocateError),

    /// The removal failed.
    Fs(VdirFsError),
}

impl VdirItemDeleteError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Locate(err) => err,
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirItemDeleteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirItemDeleteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirItemLocateError> for VdirItemDeleteError {
    fn from(err: VdirItemLocateError) -> Self {
        Self::Locate(err)
    }
}

impl From<VdirFsError> for VdirItemDeleteError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Locates the item `id` in `collection` and removes its file, a file
/// gone in between counting as removed.
pub async fn vdir_item_delete<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
    id: &str,
) -> Result<(), VdirItemDeleteError> {
    let located = vdir_item_locate(io, collection, id).await?;
    file_remove(io, &located.path).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{coroutine::script::*, item::delete::*};

    const IO: Io<Fs> = Io::new();

    #[test]
    fn removes_located_item() {
        let contacts = VdirPath::from("root/contacts");
        let steps = [
            Ask::meta("root/contacts/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_remove("root/contacts/alice.vcf").done(),
        ];

        script(vdir_item_delete(IO, &contacts, "alice"), &steps).unwrap();
    }

    #[test]
    fn a_file_gone_after_its_lookup_is_removed() {
        let contacts = VdirPath::from("root/contacts");
        let steps = [
            Ask::meta("root/contacts/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_remove("root/contacts/alice.vcf").fail(FsError::NotFound),
        ];

        script(vdir_item_delete(IO, &contacts, "alice"), &steps).unwrap();
    }

    #[test]
    fn locate_error_is_forwarded() {
        let contacts = VdirPath::from("root/contacts");
        let steps = [
            Ask::meta("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/contacts/alice.ics").fail(FsError::NotFound),
        ];

        let err = script(vdir_item_delete(IO, &contacts, "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemDeleteError::Locate(_)), "{err:?}");
    }
}
