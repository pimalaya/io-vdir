//! # Item locate
//!
//! I/O-free coroutine locating a Vdir item file by its ID.
//!
//! Probes `<collection>/<id>.vcf`, then `<collection>/<id>.ics`. An id
//! that is empty, or holds a NUL or a path separator, is refused before
//! any request.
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
//! let out = app.vdir_item_locate(&contacts, "alice").unwrap();
//!
//! println!("located {} ({:?})", out.path, out.kind);
//! # }
//! ```

use core::{error::Error, fmt};

use alloc::string::{String, ToString};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, is_file},
    item::{ICS, VCF, VdirItemKind},
    path::{VdirPath, is_stem},
};

/// Failure causes of [`vdir_item_locate`].
#[derive(Clone, Debug)]
pub enum VdirItemLocateError {
    /// No item with the given id exists in the collection.
    NotFound(String),

    /// The given id cannot name an item of the collection.
    InvalidId(String),

    /// A probe was interrupted.
    Fs(VdirFsError),
}

impl fmt::Display for VdirItemLocateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "Vdir item locate failed: item {id} not found"),
            Self::InvalidId(id) => write!(f, "Vdir item locate failed: invalid item id {id:?}"),
            Self::Fs(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl Error for VdirItemLocateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fs(err) => err.source(),
            _ => None,
        }
    }
}

impl From<VdirFsError> for VdirItemLocateError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Successful output of [`vdir_item_locate`].
#[derive(Clone, Debug)]
pub struct VdirItemLocateOutput {
    /// On-disk path of the located item file.
    pub path: VdirPath,
    /// Kind of the located item, derived from its extension.
    pub kind: VdirItemKind,
}

/// Locates the item `id` inside `collection`: its vCard file when it is
/// a regular file, symbolic links followed, else its iCalendar file.
///
/// A probe failing reads as no file there; only an interruption fails.
pub async fn vdir_item_locate<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
    id: &str,
) -> Result<VdirItemLocateOutput, VdirItemLocateError> {
    if !is_stem(id) {
        return Err(VdirItemLocateError::InvalidId(id.to_string()));
    }

    for (ext, kind) in [(VCF, VdirItemKind::Vcard), (ICS, VdirItemKind::Ical)] {
        let path = collection.join(&format!("{id}.{ext}"));

        if is_file(io, &path).await? {
            return Ok(VdirItemLocateOutput { path, kind });
        }
    }

    Err(VdirItemLocateError::NotFound(id.to_string()))
}
