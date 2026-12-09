//! # Item list
//!
//! I/O-free coroutines listing the items of a Vdir collection.
//!
//! Regular files named `<id>.vcf` or `<id>.ics` are items; anything
//! else (metadata files, leftover temporaries, directories, dangling
//! links, a bare `.vcf`) is skipped. [`vdir_item_list`] stats each item
//! and reads none: [`vdir_item_read`] and [`vdir_item_read_readable`]
//! load the bytes of the entries the caller picks, in batches of its
//! choice. [`vdir_item_list_read`] and [`vdir_item_list_read_readable`]
//! list then read the whole collection at once.
//!
//! [`vdir_item_read`]: crate::item::read::vdir_item_read
//! [`vdir_item_read_readable`]: crate::item::read::vdir_item_read_readable
//!
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_vdir::{
//!     client::VdirRun,
//!     path::VdirPath,
//! };
//!
//! io_free::app! {
//!     fs: io_free_hosts::fs::std;
//!     random: io_free_hosts::random;
//! }
//!
//! let mut app = App::new(&());
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! let entries = app.vdir_item_list(&contacts).unwrap();
//!
//! println!("found {} items", entries.len());
//! # }
//! ```

use core::{error::Error, fmt};

use alloc::{collections::BTreeSet, string::ToString, vec::Vec};

use io_free::{fs::path::FsKind, io::Io};
use log::trace;

use crate::{
    coroutine::{VdirFsError, VdirIo, dir_entries, file_meta},
    item::{
        VdirItem, VdirItemEntry, VdirItemKind,
        read::{VdirItemReadError, VdirItemReadOutput, vdir_item_read, vdir_item_read_readable},
    },
    path::{VdirPath, is_stem},
};

/// Failure causes of [`vdir_item_list`] and the listings reading their
/// items.
#[derive(Clone, Debug)]
pub enum VdirItemListError {
    /// The collection could not be listed.
    Fs(VdirFsError),

    /// The items listed could not be read.
    Read(VdirItemReadError),

    /// Something else than a directory is at the collection path.
    NotDir(VdirPath),
}

impl fmt::Display for VdirItemListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fs(err) => fmt::Display::fmt(err, f),
            Self::Read(err) => fmt::Display::fmt(err, f),
            Self::NotDir(path) => {
                write!(
                    f,
                    "Vdir item list failed: collection {path} is no directory"
                )
            }
        }
    }
}

impl Error for VdirItemListError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fs(err) => err.source(),
            Self::Read(err) => err.source(),
            Self::NotDir(_) => None,
        }
    }
}

impl From<VdirFsError> for VdirItemListError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

impl From<VdirItemReadError> for VdirItemListError {
    fn from(err: VdirItemReadError) -> Self {
        Self::Read(err)
    }
}

/// Lists the `.vcf` and `.ics` items of `collection` with their stat,
/// bytes left unread.
///
/// A missing collection lists nothing, and anything else than a
/// directory there, symbolic links followed, fails with
/// [`VdirItemListError::NotDir`]. An entry is an item when its name
/// is `<id>.vcf` or `<id>.ics` with an id that is a valid stem and the
/// directory read says a regular file is behind it, symbolic links
/// followed: then its stat is asked, one request per item, and an item
/// whose stat is no longer a regular file's, or fails, is left out. Only
/// an interruption fails a stat.
pub async fn vdir_item_list<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
) -> Result<BTreeSet<VdirItemEntry>, VdirItemListError> {
    let Some(dir) = dir_entries(io, collection).await? else {
        return Err(VdirItemListError::NotDir(collection.clone()));
    };

    let mut names = Vec::new();

    for entry in dir {
        let Some((id, ext)) = entry.name.rsplit_once('.') else {
            continue;
        };

        let Some(kind) = VdirItemKind::from_extension(ext) else {
            continue;
        };

        if !is_stem(id) || entry.kind != FsKind::File {
            continue;
        }

        names.push((id.to_string(), kind, collection.join(&entry.name)));
    }

    let mut entries = BTreeSet::new();

    for (id, kind, path) in names {
        let Some(meta) = file_meta(io, &path).await? else {
            continue;
        };

        entries.insert(VdirItemEntry {
            id,
            kind,
            path,
            meta,
        });
    }

    trace!("listed {} items", entries.len());
    Ok(entries)
}

/// Lists the items of `collection`, then reads them all as
/// [`vdir_item_read`] does: one item that cannot be read fails the
/// listing, a vanished one is left out.
pub async fn vdir_item_list_read<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
) -> Result<BTreeSet<VdirItem>, VdirItemListError> {
    let entries: Vec<_> = vdir_item_list(io, collection).await?.into_iter().collect();
    Ok(vdir_item_read(io, &entries).await?)
}

/// Lists the items of `collection`, then reads them all as
/// [`vdir_item_read_readable`] does: the items it could read beside the
/// entries it could not, with the error each read failed with.
pub async fn vdir_item_list_read_readable<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
) -> Result<VdirItemReadOutput, VdirItemListError> {
    let entries: Vec<_> = vdir_item_list(io, collection).await?.into_iter().collect();
    Ok(vdir_item_read_readable(io, &entries).await?)
}
