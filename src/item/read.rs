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
//! let entries = client.item_list(&contacts).unwrap();
//! let entries: Vec<_> = entries.into_iter().collect();
//! let out = client.item_read_readable(&entries).unwrap();
//!
//! println!("read {}, skipped {}", out.items.len(), out.unreadable.len());
//! ```

use core::{error::Error, fmt};

use alloc::collections::{BTreeMap, BTreeSet};

use io_free::{fs::FsError, io::Io};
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
fn item(entry: &VdirItemEntry, contents: alloc::vec::Vec<u8>) -> VdirItem {
    VdirItem {
        path: entry.path.clone(),
        kind: entry.kind,
        contents,
        meta: entry.meta,
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use io_free::fs::{Fs, FsError};

    use crate::{
        coroutine::{VdirFileMeta, script::*},
        item::{VdirItemEntry, VdirItemKind, read::*},
        path::VdirPath,
    };

    const IO: Io<Fs> = Io::new();

    #[test]
    fn unreadable_entry_is_reported_not_fatal() {
        let alice = entry("alice");
        let bob = entry("bob");
        let steps = [
            Ask::file_read("root/contacts/alice.vcf").then(Reply::Bytes(b"BEGIN:VCARD".into())),
            Ask::file_read("root/contacts/bob.vcf").fail(FsError::PermissionDenied),
        ];

        let entries = [alice.clone(), bob.clone()];
        let out = script(vdir_item_read_readable(IO, &entries), &steps).unwrap();

        let items: Vec<_> = out.items.into_iter().collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, alice.path);
        assert_eq!(items[0].contents, b"BEGIN:VCARD");
        assert_eq!(items[0].meta, alice.meta);

        let unreadable: Vec<_> = out.unreadable.into_iter().collect();
        assert_eq!(unreadable.len(), 1);
        assert_eq!(unreadable[0].0, bob);
        assert!(matches!(unreadable[0].1, FsError::PermissionDenied));
    }

    #[test]
    fn empty_batch_asks_nothing() {
        let out = script(vdir_item_read_readable(IO, &[]), &[]).unwrap();
        assert!(out.items.is_empty());

        let items = script(vdir_item_read(IO, &[]), &[]).unwrap();
        assert!(items.is_empty());
    }

    #[test]
    fn an_interruption_ends_the_reads() {
        let entries = [entry("alice"), entry("bob")];
        let steps = [Ask::file_read("root/contacts/alice.vcf").fail(FsError::Interrupted)];

        let VdirItemReadError::Fs(err) =
            script(vdir_item_read_readable(IO, &entries), &steps).unwrap_err();
        assert!(err.is_interrupted());
        assert_eq!(err.path.as_str(), "root/contacts/alice.vcf");
    }

    #[test]
    fn a_strict_read_fails_naming_the_entry_and_stops() {
        let entries = [entry("alice"), entry("bob")];
        let steps = [Ask::file_read("root/contacts/alice.vcf").fail(FsError::PermissionDenied)];

        let VdirItemReadError::Fs(err) = script(vdir_item_read(IO, &entries), &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/contacts/alice.vcf");
    }

    #[test]
    fn a_strict_read_leaves_a_vanished_entry_out() {
        let entries = [entry("alice"), entry("bob")];
        let steps = [
            Ask::file_read("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::file_read("root/contacts/bob.vcf").then(Reply::Bytes(b"BEGIN:VCARD".into())),
        ];

        let items = script(vdir_item_read(IO, &entries), &steps).unwrap();
        let ids: Vec<_> = items.iter().filter_map(|item| item.id()).collect();
        assert_eq!(ids, ["bob"]);
    }

    fn entry(id: &str) -> VdirItemEntry {
        VdirItemEntry {
            id: id.into(),
            kind: VdirItemKind::Vcard,
            path: VdirPath::from("root/contacts").join(&format!("{id}.vcf")),
            meta: VdirFileMeta {
                size: 11,
                ..Default::default()
            },
        }
    }
}
