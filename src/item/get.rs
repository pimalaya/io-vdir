//! # Item get
//!
//! I/O-free coroutine fetching a Vdir item by its ID.
//!
//! Locates the item file via [`vdir_item_locate`], stats it, then reads
//! its contents. The stat comes first, so an item rewritten in between
//! carries a stale stat and a conditional store of it is refused.
//!
//! [`vdir_item_locate`]: crate::item::locate::vdir_item_locate
//!
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_free::app;
//! use io_vdir::{client::VdirRun, path::VdirPath};
//!
//! app! {
//!     fs: io_fs_std;
//!     random: io_random_std;
//! }
//!
//! let mut app = App::new(&());
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! let item = app.vdir_item_get(&contacts, "alice").unwrap();
//!
//! println!("{} bytes", item.contents.len());
//! # }
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;
use io_fs::FsAsk;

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
