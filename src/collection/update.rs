//! I/O-free coroutine rewriting Vdir collection metadata atomically.
//!
//! Writes each non-empty metadata field (`display_name`,
//! `description`, `color`) to a temporary file named after random
//! bytes, `<name>.<random>.tmp`, flushes it, then renames it onto the
//! canonical name and flushes the collection directory; removes the
//! file of every other field.
//!
//! # Example
//!
//! ```rust,no_run
//! use io_vdir::{
//!     client::{VdirClient, VdirClientStd},
//!     collection::VdirCollection,
//! };
//!
//! let mut client = VdirClientStd::new("/tmp/vdir");
//! let mut collection = VdirCollection::from_path("/tmp/vdir/contacts");
//! collection.display_name = Some("Contacts".into());
//!
//! client.collection_update(&collection).unwrap();
//! ```

use core::{error::Error, fmt};

use alloc::vec::Vec;

use io_free::io::Io;

use crate::{
    collection::{COLOR, DESCRIPTION, DISPLAYNAME, VdirCollection, meta_publish},
    coroutine::{VdirFsError, VdirIo, file_remove},
    item::VdirRandom,
};

/// Failure causes of [`vdir_collection_update`].
#[derive(Clone, Debug)]
pub enum VdirCollectionUpdateError {
    /// A filesystem request of the update failed.
    Fs(VdirFsError),
}

impl VdirCollectionUpdateError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirCollectionUpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirCollectionUpdateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirFsError> for VdirCollectionUpdateError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Writes the metadata of `collection` to disk, as a desired state.
///
/// Each non-empty field is written to a temporary file named after
/// `random` and flushed, then every one is renamed into place and the
/// collection directory flushed; the file of a field absent or empty is
/// removed after, a file already gone counting as removed, and asks no
/// flush. A missing collection directory is created before its first
/// metadata file is written. A temporary file already there fails the
/// update with
/// [`FsError::AlreadyExists`](io_free::fs::FsError::AlreadyExists) naming
/// it; a failure past the first temporary file removes those not renamed
/// yet. Each update needs a `random` given to no other operation.
pub async fn vdir_collection_update<V: VdirIo>(
    io: Io<V>,
    collection: &VdirCollection,
    random: &VdirRandom,
) -> Result<(), VdirCollectionUpdateError> {
    let dir = &collection.path;

    let fields = [
        (DISPLAYNAME, &collection.display_name),
        (DESCRIPTION, &collection.description),
        (COLOR, &collection.color),
    ];

    let mut values = Vec::new();
    let mut removals = Vec::new();

    for (name, value) in fields {
        match value.as_deref().filter(|value| !value.is_empty()) {
            Some(value) => values.push((name, value)),
            None => removals.push(dir.join(name)),
        }
    }

    meta_publish(io, dir, &values, random).await?;

    for path in removals {
        file_remove(io, &path).await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError};

    use crate::{collection::update::*, coroutine::script::*, path::VdirPath};

    const IO: Io<Fs> = Io::new();

    const DISPLAYNAME_TMP: &str = "root/contacts/displayname.abababababababab.tmp";
    const DESCRIPTION_TMP: &str = "root/contacts/description.abababababababab.tmp";
    const COLOR_TMP: &str = "root/contacts/color.abababababababab.tmp";

    fn update(
        collection: &VdirCollection,
        steps: &[Step],
    ) -> Result<(), VdirCollectionUpdateError> {
        script(vdir_collection_update(IO, collection, &random()), steps)
    }

    #[test]
    fn writes_temp_files_then_renames() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: None,
            color: None,
        };

        let steps = [
            Ask::file_create(DISPLAYNAME_TMP).done(),
            Ask::file_write(DISPLAYNAME_TMP, b"Contacts").done(),
            Ask::file_sync(DISPLAYNAME_TMP).done(),
            Ask::rename(DISPLAYNAME_TMP, "root/contacts/displayname").done(),
            Ask::dir_sync("root/contacts").done(),
            Ask::file_remove("root/contacts/description").done(),
            Ask::file_remove("root/contacts/color").done(),
        ];

        update(&collection, &steps).unwrap();
    }

    #[test]
    fn no_metadata_removes_every_file() {
        let collection = VdirCollection::from_path("root/contacts");
        let steps = [
            Ask::file_remove("root/contacts/displayname").fail(FsError::NotFound),
            Ask::file_remove("root/contacts/description").done(),
            Ask::file_remove("root/contacts/color").fail(FsError::NotFound),
        ];

        update(&collection, &steps).unwrap();
    }

    #[test]
    fn a_missing_collection_is_created_before_its_metadata() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: None,
            description: None,
            color: Some("#3366ff".into()),
        };

        let steps = [
            Ask::file_create(COLOR_TMP).fail(FsError::NotFound),
            Ask::dir_create("root/contacts").done(),
            Ask::file_create(COLOR_TMP).done(),
            Ask::file_write(COLOR_TMP, b"#3366ff").done(),
            Ask::file_sync(COLOR_TMP).done(),
            Ask::rename(COLOR_TMP, "root/contacts/color").done(),
            Ask::dir_sync("root/contacts").done(),
            Ask::file_remove("root/contacts/displayname").done(),
            Ask::file_remove("root/contacts/description").done(),
        ];

        update(&collection, &steps).unwrap();
    }

    #[test]
    fn a_removal_failing_fails_naming_the_file() {
        let collection = VdirCollection::from_path("root/contacts");
        let steps = [Ask::file_remove("root/contacts/displayname").fail(FsError::PermissionDenied)];

        let VdirCollectionUpdateError::Fs(err) = update(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/contacts/displayname");
    }

    #[test]
    fn a_temporary_file_already_there_fails_the_update_naming_it() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: None,
            color: None,
        };
        let steps = [Ask::file_create(DISPLAYNAME_TMP).fail(FsError::AlreadyExists)];

        let VdirCollectionUpdateError::Fs(err) = update(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::AlreadyExists), "{err:?}");
        assert_eq!(err.path.as_str(), DISPLAYNAME_TMP);
    }

    #[test]
    fn a_write_failing_removes_every_temporary_file_written() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: Some("Mine".into()),
            color: None,
        };
        let steps = [
            Ask::file_create(DISPLAYNAME_TMP).done(),
            Ask::file_write(DISPLAYNAME_TMP, b"Contacts").done(),
            Ask::file_sync(DISPLAYNAME_TMP).done(),
            Ask::file_create(DESCRIPTION_TMP).done(),
            Ask::file_write(DESCRIPTION_TMP, b"Mine").fail(FsError::PermissionDenied),
            Ask::file_remove(DESCRIPTION_TMP).done(),
            Ask::file_remove(DISPLAYNAME_TMP).done(),
        ];

        let VdirCollectionUpdateError::Fs(err) = update(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), DESCRIPTION_TMP);
    }

    #[test]
    fn a_file_flush_failing_removes_every_temporary_file_written() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: Some("Mine".into()),
            color: None,
        };
        let steps = [
            Ask::file_create(DISPLAYNAME_TMP).done(),
            Ask::file_write(DISPLAYNAME_TMP, b"Contacts").done(),
            Ask::file_sync(DISPLAYNAME_TMP).done(),
            Ask::file_create(DESCRIPTION_TMP).done(),
            Ask::file_write(DESCRIPTION_TMP, b"Mine").done(),
            Ask::file_sync(DESCRIPTION_TMP).fail(FsError::PermissionDenied),
            Ask::file_remove(DESCRIPTION_TMP).done(),
            Ask::file_remove(DISPLAYNAME_TMP).done(),
        ];

        let VdirCollectionUpdateError::Fs(err) = update(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), DESCRIPTION_TMP);
    }

    #[test]
    fn a_directory_flush_failing_fails_naming_the_collection() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: None,
            color: None,
        };
        let steps = [
            Ask::file_create(DISPLAYNAME_TMP).done(),
            Ask::file_write(DISPLAYNAME_TMP, b"Contacts").done(),
            Ask::file_sync(DISPLAYNAME_TMP).done(),
            Ask::rename(DISPLAYNAME_TMP, "root/contacts/displayname").done(),
            Ask::dir_sync("root/contacts").fail(FsError::PermissionDenied),
        ];

        let VdirCollectionUpdateError::Fs(err) = update(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/contacts");
    }
}
