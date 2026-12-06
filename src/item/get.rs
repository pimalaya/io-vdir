//! I/O-free coroutine fetching a Vdir item by its ID.
//!
//! Locates the item file via [`vdir_item_locate`], stats it, then reads
//! its contents. The stat comes first, so an item rewritten in between
//! carries a stale stat and a conditional store of it is refused.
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
//! let item = client.item_get(&contacts, "alice").unwrap();
//!
//! println!("{} bytes", item.contents.len());
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, at, file_meta},
    item::{VdirItem, locate::*},
    path::VdirPath,
};

/// Failure causes of [`vdir_item_get`].
#[derive(Clone, Debug)]
pub enum VdirItemGetError {
    /// The inner locate coroutine failed.
    Locate(VdirItemLocateError),

    /// The located item file is no longer a regular file, or cannot be
    /// stat'd.
    Unreadable(VdirPath),

    /// The stat was interrupted, or the read of the located item file
    /// failed.
    Fs(VdirFsError),
}

impl fmt::Display for VdirItemGetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Locate(err) => fmt::Display::fmt(err, f),
            Self::Unreadable(path) => {
                write!(f, "Vdir item get failed: cannot read item file {path}")
            }
            Self::Fs(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl Error for VdirItemGetError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Locate(err) => err.source(),
            Self::Unreadable(_) => None,
            Self::Fs(err) => err.source(),
        }
    }
}

impl From<VdirItemLocateError> for VdirItemGetError {
    fn from(err: VdirItemLocateError) -> Self {
        Self::Locate(err)
    }
}

impl From<VdirFsError> for VdirItemGetError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Locates the item `id` in `collection`, stats it, then reads it.
pub async fn vdir_item_get<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
    id: &str,
) -> Result<VdirItem, VdirItemGetError> {
    let VdirItemLocateOutput { path, kind } = vdir_item_locate(io, collection, id).await?;

    let Some(meta) = file_meta(io, &path).await? else {
        return Err(VdirItemGetError::Unreadable(path));
    };

    let contents = io.file_read(path.as_str()).await.map_err(at(&path))?;

    Ok(VdirItem {
        path,
        kind,
        contents,
        meta,
    })
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{
        coroutine::{VdirFileMeta, script::*},
        item::{VdirItemKind, get::*},
    };

    const IO: Io<Fs> = Io::new();

    fn contacts() -> VdirPath {
        VdirPath::from("root/contacts")
    }

    #[test]
    fn locates_then_reads_contents() {
        let vcf = "root/contacts/alice.vcf";
        let steps = [
            Ask::meta(vcf).then(Reply::Kind(FsKind::File)),
            Ask::meta(vcf).then(file(11, 1)),
            Ask::file_read(vcf).then(Reply::Bytes(b"BEGIN:VCARD".into())),
        ];

        let item = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap();
        assert_eq!(item.path.as_str(), vcf);
        assert_eq!(item.kind, VdirItemKind::Vcard);
        assert_eq!(item.contents, b"BEGIN:VCARD");
        let meta = VdirFileMeta {
            size: 11,
            mtime_secs: 1,
            ..Default::default()
        };
        assert_eq!(item.meta, meta);
    }

    #[test]
    fn unread_file_returns_error() {
        let vcf = "root/contacts/alice.vcf";
        let steps = [
            Ask::meta(vcf).then(Reply::Kind(FsKind::File)),
            Ask::meta(vcf).then(file(11, 1)),
            Ask::file_read(vcf).fail(FsError::PermissionDenied),
        ];

        let err = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap_err();
        let VdirItemGetError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), vcf);
    }

    #[test]
    fn a_file_gone_before_its_stat_is_unreadable() {
        let vcf = "root/contacts/alice.vcf";
        let steps = [
            Ask::meta(vcf).then(Reply::Kind(FsKind::File)),
            Ask::meta(vcf).fail(FsError::NotFound),
        ];

        let err = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemGetError::Unreadable(path) if path.as_str() == vcf));
    }

    #[test]
    fn locate_error_is_forwarded() {
        let steps = [
            Ask::meta("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/contacts/alice.ics").fail(FsError::NotFound),
        ];

        let err = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemGetError::Locate(_)), "{err:?}");
    }
}
