//! # Item move
//!
//! I/O-free coroutine moving a Vdir item across collections.
//!
//! Locates the source item via [`vdir_item_locate`], then renames it
//! into the target collection keeping the same id and extension.
//!
//! [`vdir_item_locate`]: crate::item::locate::vdir_item_locate
//!
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_vdir::{client::VdirRun, path::VdirPath};
//!
//! io_free::app! {
//!     fs: io_free_hosts::fs::std;
//!     random: io_free_hosts::random;
//! }
//!
//! let mut app = App::new(&());
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! let work = VdirPath::from("/tmp/vdir/work");
//! app.vdir_item_move(&contacts, &work, "alice").unwrap();
//! # }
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
