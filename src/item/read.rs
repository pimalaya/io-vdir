//! # Item read
//!
//! I/O-free coroutines reading the bytes of listed Vdir items.
//!
//! Take the entries [`vdir_item_list`] returned, or any part of them:
//! the caller picks the batch, so a large collection never has to sit in
//! memory at once. [`vdir_item_read_readable`] reports an entry it could
//! not read beside the items it could; [`vdir_item_read`] fails on it
//! instead, but for an entry whose file is gone since the listing.
//!
//! [`vdir_item_list`]: crate::item::list::vdir_item_list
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
//! let entries = app.vdir_item_list(&contacts).unwrap();
//! let entries: Vec<_> = entries.into_iter().collect();
//! let out = app.vdir_item_read_readable(&entries).unwrap();
//!
//! println!("read {}, skipped {}", out.items.len(), out.unreadable.len());
//! # }
//! ```

use core::{error::Error, fmt};

use alloc::{
    collections::{BTreeMap, BTreeSet},
    vec::Vec,
};

use io_free::io::Io;
use io_fs::{FsAsk, FsError};
use log::trace;

use crate::{
    coroutine::{VdirFsError, VdirIo, at},
    item::{VdirItem, VdirItemEntry},
};

/// Failure causes of [`vdir_item_read`] and [`vdir_item_read_readable`].
#[derive(Clone, Debug)]
pub enum VdirItemReadError {
    /// A read failed: interrupted, or, for [`vdir_item_read`], failing
    /// for another reason than a file gone.
    Fs(VdirFsError),
}

impl VdirItemReadError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirItemReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirItemReadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirFsError> for VdirItemReadError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Successful output of [`vdir_item_read_readable`].
#[derive(Clone, Debug, Default)]
pub struct VdirItemReadOutput {
    /// Items whose bytes were read.
    pub items: BTreeSet<VdirItem>,
    /// Entries whose file could not be read, with the error each read
    /// failed with ([`FsError::NotFound`] for a file gone since the
    /// listing).
    pub unreadable: BTreeMap<VdirItemEntry, FsError>,
}

/// Reads the bytes of `entries`, one request per entry, returning the
/// items beside the entries that could not be read with the error each
/// read failed with.
///
/// An entry that cannot be read is no item with empty bytes and no
/// failure: the caller holds both. Only an interruption fails, at once.
pub async fn vdir_item_read_readable<V: VdirIo>(
    io: Io<V>,
    entries: &[VdirItemEntry],
) -> Result<VdirItemReadOutput, VdirItemReadError> {
    let mut out = VdirItemReadOutput::default();

    for entry in entries {
        match io.file_read(entry.path.as_str()).await {
            Ok(contents) => {
                out.items.insert(item(entry, contents));
            }
            Err(FsError::Interrupted) => {
                return Err(at(&entry.path)(FsError::Interrupted).into());
            }
            Err(err) => {
                trace!("read {} failed: {err}", entry.path);
                out.unreadable.insert(entry.clone(), err);
            }
        }
    }

    trace!("read {} items", out.items.len());
    trace!("skipped {} unreadable items", out.unreadable.len());
    Ok(out)
}

/// Reads the bytes of `entries`, one request per entry.
///
/// An entry that cannot be read fails the batch naming its path, so a
/// caller comparing listings never takes it for a deleted item. An entry
/// whose file is gone since the listing ([`FsError::NotFound`]) was
/// deleted: it is left out without failing.
pub async fn vdir_item_read<V: VdirIo>(
    io: Io<V>,
    entries: &[VdirItemEntry],
) -> Result<BTreeSet<VdirItem>, VdirItemReadError> {
    let mut items = BTreeSet::new();

    for entry in entries {
        match io.file_read(entry.path.as_str()).await {
            Ok(contents) => {
                items.insert(item(entry, contents));
            }
            Err(FsError::NotFound) => trace!("skip vanished item {}", entry.path),
            Err(err) => return Err(at(&entry.path)(err).into()),
        }
    }

    trace!("read {} items", items.len());
    Ok(items)
}

/// The item of `entry` holding `contents`.
fn item(entry: &VdirItemEntry, contents: Vec<u8>) -> VdirItem {
    VdirItem {
        path: entry.path.clone(),
        kind: entry.kind,
        contents,
        meta: entry.meta,
    }
}
