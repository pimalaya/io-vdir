//! I/O-free coroutine listing every Vdir collection directly under a
//! root directory.
//!
//! A collection is any subdirectory of the root whose name does not
//! start with a dot; existing `displayname`, `description` and `color`
//! marker files are loaded to populate the corresponding optional
//! fields.
//!
//! # Example
//!
//! ```rust,no_run
//! use io_vdir::client::{VdirClient, VdirClientStd};
//!
//! let mut client = VdirClientStd::new("/tmp/vdir");
//! let collections = client.collection_list().unwrap();
//!
//! println!("found {} collections", collections.len());
//! ```

use core::{error::Error, fmt};

use alloc::{
    collections::BTreeSet,
    string::{String, ToString},
};

use io_free::{
    fs::{FsError, FsKind},
    io::Io,
};
use log::trace;

use crate::{
    collection::{COLOR, DESCRIPTION, DISPLAYNAME, VdirCollection},
    coroutine::{VdirFsError, VdirIo, at, dir_entries, is_file},
    path::VdirPath,
};

/// Failure causes of [`vdir_collection_list`].
#[derive(Clone, Debug)]
pub enum VdirCollectionListError {
    /// The root could not be listed, or a metadata file read.
    Fs(VdirFsError),

    /// Something else than a directory is at the root.
    NotDir(VdirPath),
}

impl fmt::Display for VdirCollectionListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fs(err) => fmt::Display::fmt(err, f),
            Self::NotDir(path) => {
                write!(
                    f,
                    "Vdir collection list failed: root {path} is no directory"
                )
            }
        }
    }
}

impl Error for VdirCollectionListError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fs(err) => err.source(),
            Self::NotDir(_) => None,
        }
    }
}

impl From<VdirFsError> for VdirCollectionListError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Lists every collection directly under `root`, metadata loaded.
///
/// A missing root lists nothing, and anything else than a directory
/// there, symbolic links followed, fails with
/// [`VdirCollectionListError::NotDir`]. An entry is a collection when it
/// is a directory, symbolic links followed, and its name does not start
/// with a dot. A metadata file is read when it is a regular file: a
/// missing one, or anything else under its name, gives no value, and so
/// does one holding only white space; one that cannot be read fails the
/// listing naming it.
pub async fn vdir_collection_list<V: VdirIo>(
    io: Io<V>,
    root: &VdirPath,
) -> Result<BTreeSet<VdirCollection>, VdirCollectionListError> {
    let Some(entries) = dir_entries(io, root).await? else {
        return Err(VdirCollectionListError::NotDir(root.clone()));
    };

    let mut paths = BTreeSet::new();

    for entry in entries {
        if entry.name.starts_with('.') || entry.kind != FsKind::Dir {
            continue;
        }

        paths.insert(root.join(&entry.name));
    }

    let mut collections = BTreeSet::new();

    for path in paths {
        let display_name = meta_read(io, &path.join(DISPLAYNAME)).await?;
        let description = meta_read(io, &path.join(DESCRIPTION)).await?;
        let color = meta_read(io, &path.join(COLOR)).await?;

        collections.insert(VdirCollection {
            path,
            display_name,
            description,
            color,
        });
    }

    trace!("found {} collections", collections.len());
    Ok(collections)
}

/// The trimmed value of the metadata file `path`, none when it holds
/// nothing but white space, is missing, or is no regular file.
///
/// The file is read at once: only a read failing for another reason than
/// a missing path asks whether a regular file is there, which then fails
/// the read naming it.
async fn meta_read<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<Option<String>, VdirFsError> {
    let bytes = match io.file_read(path.as_str()).await {
        Ok(bytes) => bytes,
        Err(FsError::NotFound) => return Ok(None),
        Err(FsError::Interrupted) => return Err(at(path)(FsError::Interrupted)),
        Err(err) => {
            return match is_file(io, path).await? {
                true => Err(at(path)(err)),
                false => Ok(None),
            };
        }
    };

    let value = String::from_utf8_lossy(&bytes).trim().to_string();
    Ok(Some(value).filter(|value| !value.is_empty()))
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{collection::list::*, coroutine::script::*};

    const IO: Io<Fs> = Io::new();

    #[test]
    fn empty_root_yields_no_collections() {
        let root = VdirPath::from("root");
        let steps = [Ask::dir_read("root").then(entries(&[]))];

        let collections = script(vdir_collection_list(IO, &root), &steps).unwrap();
        assert!(collections.is_empty());
    }

    #[test]
    fn a_missing_root_yields_no_collections() {
        let root = VdirPath::from("root");
        let steps = [
            Ask::dir_read("root").fail(FsError::NotFound),
            Ask::meta("root").fail(FsError::NotFound),
        ];

        let collections = script(vdir_collection_list(IO, &root), &steps).unwrap();
        assert!(collections.is_empty());
    }

    #[test]
    fn a_root_that_is_no_directory_fails_naming_it() {
        let root = VdirPath::from("root");
        let steps = [
            Ask::dir_read("root").fail(FsError::NotFound),
            Ask::meta("root").then(Reply::Kind(FsKind::File)),
        ];

        let err = script(vdir_collection_list(IO, &root), &steps).unwrap_err();
        assert!(
            matches!(&err, VdirCollectionListError::NotDir(path) if *path == root),
            "{err:?}"
        );
    }

    #[test]
    fn bare_collection_without_metadata() {
        let root = VdirPath::from("root");
        let steps = [
            Ask::dir_read("root").then(entries(&[
                ("contacts", FsKind::Dir),
                ("file.vcf", FsKind::File),
                ("dangling", FsKind::Missing),
            ])),
            Ask::file_read("root/contacts/displayname").fail(FsError::NotFound),
            Ask::file_read("root/contacts/description").fail(FsError::NotFound),
            Ask::file_read("root/contacts/color").fail(FsError::NotFound),
        ];

        let collections = script(vdir_collection_list(IO, &root), &steps).unwrap();
        assert_eq!(collections.len(), 1);
        assert_eq!(collections.iter().next().unwrap().id(), "contacts");
    }

    #[test]
    fn dotfiles_are_skipped() {
        let root = VdirPath::from("root");
        let steps = [Ask::dir_read("root").then(entries(&[(".hidden", FsKind::Dir)]))];

        let collections = script(vdir_collection_list(IO, &root), &steps).unwrap();
        assert!(collections.is_empty());
    }

    #[test]
    fn metadata_is_trimmed_and_white_space_is_no_value() {
        let root = VdirPath::from("root");
        let steps = [
            Ask::dir_read("root").then(entries(&[("contacts", FsKind::Dir)])),
            Ask::file_read("root/contacts/displayname").then(Reply::Bytes(b" Contacts\n".into())),
            Ask::file_read("root/contacts/description").then(Reply::Bytes(b" \n".into())),
            Ask::file_read("root/contacts/color").then(Reply::Bytes(b"#3366ff".into())),
        ];

        let collections = script(vdir_collection_list(IO, &root), &steps).unwrap();
        let contacts = collections.into_iter().next().unwrap();
        assert_eq!(contacts.display_name.as_deref(), Some("Contacts"));
        assert_eq!(contacts.description, None);
        assert_eq!(contacts.color.as_deref(), Some("#3366ff"));
    }

    #[test]
    fn a_metadata_name_that_is_no_file_gives_no_value() {
        let root = VdirPath::from("root");
        let err = || FsError::failed(core::fmt::Error);
        let steps = [
            Ask::dir_read("root").then(entries(&[("contacts", FsKind::Dir)])),
            Ask::file_read("root/contacts/displayname").fail(err()),
            Ask::meta("root/contacts/displayname").then(Reply::Kind(FsKind::Dir)),
            Ask::file_read("root/contacts/description").fail(FsError::NotFound),
            Ask::file_read("root/contacts/color").fail(FsError::NotFound),
        ];

        let collections = script(vdir_collection_list(IO, &root), &steps).unwrap();
        assert_eq!(collections.into_iter().next().unwrap().display_name, None);
    }

    #[test]
    fn an_unreadable_metadata_file_fails_the_listing_naming_it() {
        let root = VdirPath::from("root");
        let steps = [
            Ask::dir_read("root").then(entries(&[("contacts", FsKind::Dir)])),
            Ask::file_read("root/contacts/displayname").fail(FsError::PermissionDenied),
            Ask::meta("root/contacts/displayname").then(Reply::Kind(FsKind::File)),
        ];

        let err = script(vdir_collection_list(IO, &root), &steps).unwrap_err();
        let VdirCollectionListError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/contacts/displayname");
    }
}
