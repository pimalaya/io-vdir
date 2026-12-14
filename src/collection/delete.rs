//! # Collection delete
//!
//! I/O-free coroutine deleting a Vdir collection and all its contents.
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
//! app.vdir_collection_delete(&VdirPath::from("/tmp/vdir/contacts")).unwrap();
//! # }
//! ```

use core::{error::Error, fmt};

use io_free::io::Io;
use io_fs::FsAsk;

use crate::{
    coroutine::{VdirFsError, VdirIo, at},
    path::VdirPath,
};

/// Failure causes of [`vdir_collection_delete`].
#[derive(Clone, Debug)]
pub enum VdirCollectionDeleteError {
    /// The removal of the collection directory failed, a missing one
    /// included.
    Fs(VdirFsError),
}

impl VdirCollectionDeleteError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirCollectionDeleteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirCollectionDeleteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirFsError> for VdirCollectionDeleteError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Removes the collection directory `path` with everything inside.
pub async fn vdir_collection_delete<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
) -> Result<(), VdirCollectionDeleteError> {
    io.dir_remove(path.as_str(), true).await.map_err(at(path))?;
    Ok(())
}
