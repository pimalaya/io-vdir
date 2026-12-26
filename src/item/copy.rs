//! # Item copy
//!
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
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_free::app;
//! use io_vdir::{
//!     client::VdirRun,
//!     path::VdirPath,
//! };
//!
//! app! {
//!     fs: io_fs_std;
//!     random: io_random_std;
//! }
//!
//! let mut app = App::new(&());
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! let work = VdirPath::from("/tmp/vdir/work");
//! app.vdir_item_copy(&contacts, &work, "alice").unwrap();
//! # }
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;
use io_fs::FsAsk;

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
