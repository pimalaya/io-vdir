//! I/O-free coroutine moving a Vdir item across collections.
//!
//! Locates the source item via [`vdir_item_locate`], then renames it
//! into the target collection keeping the same id and extension.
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
//! let work = VdirPath::from("/tmp/vdir/work");
//! client.item_move(&contacts, &work, "alice").unwrap();
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, rename},
    item::locate::*,
    path::VdirPath,
};

/// Failure causes of [`vdir_item_move`].
#[derive(Clone, Debug)]
pub enum VdirItemMoveError {
    /// The inner locate coroutine failed.
    Locate(VdirItemLocateError),

    /// The rename failed.
    Fs(VdirFsError),
}

impl VdirItemMoveError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Locate(err) => err,
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirItemMoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirItemMoveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirItemLocateError> for VdirItemMoveError {
    fn from(err: VdirItemLocateError) -> Self {
        Self::Locate(err)
    }
}

impl From<VdirFsError> for VdirItemMoveError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Moves the item `id` from `source` into `target` with one rename,
/// keeping its id and extension, replacing an item stored there under
/// the id.
pub async fn vdir_item_move<V: VdirIo>(
    io: Io<V>,
    source: &VdirPath,
    target: &VdirPath,
    id: &str,
) -> Result<(), VdirItemMoveError> {
    let located = vdir_item_locate(io, source, id).await?;
    let ext = located.kind.extension();
    let target_path = target.join(&format!("{id}.{ext}"));
    rename(io, &located.path, &target_path).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{coroutine::script::*, item::r#move::*};

    const IO: Io<Fs> = Io::new();

    #[test]
    fn moves_located_source_to_target() {
        let (a, b) = (VdirPath::from("root/a"), VdirPath::from("root/b"));
        let steps = [
            Ask::meta("root/a/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/a/alice.ics").then(Reply::Kind(FsKind::File)),
            Ask::rename("root/a/alice.ics", "root/b/alice.ics").done(),
        ];

        script(vdir_item_move(IO, &a, &b, "alice"), &steps).unwrap();
    }

    #[test]
    fn locate_error_is_forwarded() {
        let (a, b) = (VdirPath::from("root/a"), VdirPath::from("root/b"));
        let steps = [
            Ask::meta("root/a/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/a/alice.ics").fail(FsError::NotFound),
        ];

        let err = script(vdir_item_move(IO, &a, &b, "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemMoveError::Locate(_)), "{err:?}");
    }
}
