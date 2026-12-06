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
//!
//! println!("found {} items", entries.len());
//! ```

use core::{error::Error, fmt};

use alloc::{collections::BTreeSet, string::ToString, vec::Vec};

use io_free::{fs::FsKind, io::Io};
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

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{
        coroutine::{VdirFileMeta, script::*},
        item::list::*,
    };

    const IO: Io<Fs> = Io::new();

    fn contacts() -> VdirPath {
        VdirPath::from("root/contacts")
    }

    #[test]
    fn lists_vcf_and_ics_files_without_reading_them() {
        let steps = [
            Ask::dir_read("root/contacts").then(entries(&[
                ("alice.vcf", FsKind::File),
                (".bob.ics", FsKind::File),
                ("displayname", FsKind::File),
                ("alice.vcf.0011223344556677.tmp", FsKind::File),
                ("displayname.0011223344556677.tmp", FsKind::File),
            ])),
            Ask::meta("root/contacts/alice.vcf").then(file(11, 1)),
            Ask::meta("root/contacts/.bob.ics").then(file(11, 1)),
        ];

        let entries = script(vdir_item_list(IO, &contacts()), &steps).unwrap();

        let meta = VdirFileMeta {
            size: 11,
            mtime_secs: 1,
            ..Default::default()
        };
        let bob = VdirItemEntry {
            id: ".bob".into(),
            kind: VdirItemKind::Ical,
            path: VdirPath::from("root/contacts/.bob.ics"),
            meta,
        };
        let alice = VdirItemEntry {
            id: "alice".into(),
            kind: VdirItemKind::Vcard,
            path: VdirPath::from("root/contacts/alice.vcf"),
            meta,
        };
        assert_eq!(entries, BTreeSet::from_iter([bob, alice]));
    }

    #[test]
    fn bare_extension_is_not_an_item() {
        let steps = [
            Ask::dir_read("root/contacts").then(entries(&[
                ("alice.vcf", FsKind::File),
                (".vcf", FsKind::File),
                (".ics", FsKind::File),
            ])),
            Ask::meta("root/contacts/alice.vcf").then(file(11, 1)),
        ];

        let entries = script(vdir_item_list(IO, &contacts()), &steps).unwrap();
        assert_eq!(entries.len(), 1);
    }

    #[test]
    fn entry_that_is_not_a_file_is_skipped() {
        let steps = [
            Ask::dir_read("root/contacts").then(entries(&[
                ("alice.vcf", FsKind::File),
                ("folder.ics", FsKind::Dir),
                ("dangling.vcf", FsKind::Missing),
                ("gone.vcf", FsKind::File),
                ("socket.vcf", FsKind::Other),
            ])),
            Ask::meta("root/contacts/alice.vcf").then(file(11, 1)),
            Ask::meta("root/contacts/gone.vcf").fail(FsError::NotFound),
        ];

        let entries = script(vdir_item_list(IO, &contacts()), &steps).unwrap();
        let paths: Vec<_> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["root/contacts/alice.vcf"]);
    }

    #[test]
    fn empty_collection_yields_no_items() {
        let steps = [Ask::dir_read("root/contacts").then(entries(&[]))];

        let items = script(vdir_item_list(IO, &contacts()), &steps).unwrap();
        assert!(items.is_empty());
    }

    #[test]
    fn a_missing_collection_yields_no_items() {
        let steps = [
            Ask::dir_read("root/contacts").fail(FsError::NotFound),
            Ask::meta("root/contacts").fail(FsError::NotFound),
        ];

        let items = script(vdir_item_list(IO, &contacts()), &steps).unwrap();
        assert!(items.is_empty());
    }

    #[test]
    fn a_collection_path_that_is_no_directory_fails_naming_it() {
        for found in [Reply::Kind(FsKind::File), Reply::Kind(FsKind::Other)] {
            let steps = [
                Ask::dir_read("root/contacts").fail(FsError::NotFound),
                Ask::meta("root/contacts").then(found),
            ];

            let err = script(vdir_item_list(IO, &contacts()), &steps).unwrap_err();
            assert!(
                matches!(&err, VdirItemListError::NotDir(path) if *path == contacts()),
                "{err:?}"
            );
        }
    }

    #[test]
    fn a_collection_path_that_cannot_be_probed_fails_naming_it() {
        let steps = [
            Ask::dir_read("root/contacts").fail(FsError::NotFound),
            Ask::meta("root/contacts").fail(FsError::PermissionDenied),
        ];

        let err = script(vdir_item_list(IO, &contacts()), &steps).unwrap_err();
        let VdirItemListError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path, contacts());
    }
    #[test]
    fn a_listing_costs_one_read_and_one_stat_per_item() {
        let names: Vec<_> = (0..50).map(|i| format!("{i}.vcf")).collect();
        let listed: Vec<_> = names
            .iter()
            .map(|name| (name.as_str(), FsKind::File))
            .collect();

        let run = host(vdir_item_list(IO, &contacts()), |ask| match ask {
            Ask::DirRead(_) => entries(&listed),
            _ => file(1, 1),
        });
        assert_eq!(run.output.unwrap().len(), 50);

        let reads = run.asks.iter().filter(|ask| matches!(ask, Ask::DirRead(_)));
        let stats = run.asks.iter().filter(|ask| matches!(ask, Ask::Meta(_)));
        assert_eq!(reads.count(), 1);
        assert_eq!(stats.count(), 50);
        assert_eq!(run.asks.len(), 51, "a listing reads no item");
    }
}
