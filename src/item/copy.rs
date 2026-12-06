//! I/O-free coroutine copying a Vdir item across collections.
//!
//! Locates the source item via [`vdir_item_locate`], then copies it into
//! the target collection keeping the same id and extension.
//!
//! The bytes land on a `.tmp` sibling of the target, named from random
//! bytes, are flushed, and one rename publishes them, the target
//! collection flushed after it, as [`vdir_item_store`] writes its own.
//! Keeping the id means the target name may already hold an
//! item, and staging is what keeps that item whole until the copy is
//! complete: it is replaced in one step or not at all.
//!
//! [`vdir_item_locate`]: crate::item::locate::vdir_item_locate
//! [`vdir_item_store`]: crate::item::store::vdir_item_store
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
//! client.item_copy(&contacts, &work, "alice").unwrap();
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, at, dir_sync, tmp_create, tmp_discard, tmp_rename, tmp_sync},
    item::{VdirRandom, build_paths, locate::*},
    path::VdirPath,
};

/// Failure causes of [`vdir_item_copy`].
#[derive(Clone, Debug)]
pub enum VdirItemCopyError {
    /// The inner locate coroutine failed.
    Locate(VdirItemLocateError),

    /// A filesystem request of the copy failed.
    Fs(VdirFsError),
}

impl VdirItemCopyError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Locate(err) => err,
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirItemCopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirItemCopyError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirItemLocateError> for VdirItemCopyError {
    fn from(err: VdirItemLocateError) -> Self {
        Self::Locate(err)
    }
}

impl From<VdirFsError> for VdirItemCopyError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Copies the item `id` from `source` into `target`, keeping its id and
/// extension, through a temporary file of `target` named after
/// `random`.
///
/// The temporary file is first created empty, only when none is there
/// (a missing `target` fails the copy naming it), then the bytes are
/// copied over it, a copy failing removing it and naming the source,
/// and flushed, a flush failing removing it. A rename publishes the
/// item, replacing one stored under the id, a rename failing removing
/// the temporary file, and `target` is flushed last: that flush failing
/// fails the copy naming `target`, the item in place. Each copy needs a
/// `random` given to no other operation.
pub async fn vdir_item_copy<V: VdirIo>(
    io: Io<V>,
    source: &VdirPath,
    target: &VdirPath,
    id: &str,
    random: &VdirRandom,
) -> Result<(), VdirItemCopyError> {
    let located = vdir_item_locate(io, source, id).await?;
    let (tmp_path, final_path) = build_paths(target, id, located.kind, random.tmp);

    tmp_create(io, None, &tmp_path).await?;

    let reply = io.file_copy(located.path.as_str(), tmp_path.as_str()).await;

    if let Err(err) = reply.map_err(at(&located.path)) {
        if !err.is_interrupted() {
            tmp_discard(io, &tmp_path).await?;
        }
        return Err(err.into());
    }

    tmp_sync(io, &tmp_path).await?;
    tmp_rename(io, &tmp_path, &final_path).await?;
    dir_sync(io, target).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{coroutine::script::*, item::copy::*};

    const IO: Io<Fs> = Io::new();

    const STAGED: &str = "root/b/alice.vcf.abababababababab.tmp";

    fn copy(steps: &[Step]) -> Result<(), VdirItemCopyError> {
        let (a, b) = (VdirPath::from("root/a"), VdirPath::from("root/b"));
        let random = random();
        script(vdir_item_copy(IO, &a, &b, "alice", &random), steps)
    }

    #[test]
    fn copies_located_source_through_tmp() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).done(),
            Ask::rename(STAGED, "root/b/alice.vcf").done(),
            Ask::dir_sync("root/b").done(),
        ];

        copy(&steps).unwrap();
    }

    #[test]
    fn a_file_flush_failing_removes_its_tmp_file() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).fail(FsError::PermissionDenied),
            Ask::file_remove(STAGED).done(),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), STAGED);
    }

    #[test]
    fn a_directory_flush_failing_fails_the_copy_naming_the_target() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).done(),
            Ask::rename(STAGED, "root/b/alice.vcf").done(),
            Ask::dir_sync("root/b").fail(FsError::PermissionDenied),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/b");
    }

    #[test]
    fn a_failed_copy_removes_its_tmp_file_and_names_the_source() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).fail(FsError::PermissionDenied),
            Ask::file_remove(STAGED).done(),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/a/alice.vcf");
    }

    #[test]
    fn a_missing_target_fails_the_copy_naming_the_tmp_file() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).fail(FsError::NotFound),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::NotFound), "{err:?}");
        assert_eq!(err.path.as_str(), STAGED);
    }

    #[test]
    fn locate_error_is_forwarded() {
        let steps = [
            Ask::meta("root/a/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/a/alice.ics").fail(FsError::NotFound),
        ];

        let err = copy(&steps).unwrap_err();
        assert!(matches!(err, VdirItemCopyError::Locate(_)), "{err:?}");
    }

    #[test]
    fn a_failed_rename_removes_its_tmp_file() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).done(),
            Ask::rename(STAGED, "root/b/alice.vcf").fail(FsError::PermissionDenied),
            Ask::file_remove(STAGED).done(),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), STAGED);
    }
}
