//! I/O-free coroutine creating a Vdir collection.
//!
//! Creates the collection directory first; then, when the collection
//! carries metadata (`display_name`, `description` or `color`), writes
//! the corresponding marker files.
//!
//! Each marker file lands on a temporary sibling named after random
//! bytes, `<name>.<random>.tmp`, is flushed and renamed into place, as
//! [`vdir_collection_update`] writes them, so a reader scanning the new
//! collection reads a whole value or no file at all. The collection
//! directory is flushed after the renames.
//!
//! [`vdir_collection_update`]: crate::collection::update::vdir_collection_update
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
//! client.collection_create(&collection).unwrap();
//! ```

use core::{error::Error, fmt};

use alloc::vec::Vec;

use io_free::io::Io;

use crate::{
    collection::{COLOR, DESCRIPTION, DISPLAYNAME, VdirCollection, meta_publish},
    coroutine::{VdirFsError, VdirIo, at},
    item::VdirRandom,
};

/// Failure causes of [`vdir_collection_create`].
#[derive(Clone, Debug)]
pub enum VdirCollectionCreateError {
    /// A filesystem request of the creation failed.
    Fs(VdirFsError),
}

impl VdirCollectionCreateError {
    /// The error this one forwards, message and source alike.
    fn inner(&self) -> &(dyn Error + 'static) {
        match self {
            Self::Fs(err) => err,
        }
    }
}

impl fmt::Display for VdirCollectionCreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.inner(), f)
    }
}

impl Error for VdirCollectionCreateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.inner().source()
    }
}

impl From<VdirFsError> for VdirCollectionCreateError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Creates the directory of `collection` and its missing parents, then
/// writes each non-empty metadata field of it to a temporary file named
/// after `random`, flushed, renames them all into place and flushes the
/// directory when it wrote any.
///
/// A collection directory already there is no failure: its metadata
/// files are written over. A temporary file already there fails the
/// creation with
/// [`FsError::AlreadyExists`](io_free::fs::FsError::AlreadyExists) naming
/// it; a failure past the first temporary file removes those not renamed
/// yet. Each creation needs a `random` given to no other operation.
pub async fn vdir_collection_create<V: VdirIo>(
    io: Io<V>,
    collection: &VdirCollection,
    random: &VdirRandom,
) -> Result<(), VdirCollectionCreateError> {
    let dir = &collection.path;
    io.dir_create(dir.as_str()).await.map_err(at(dir))?;

    let fields = [
        (DISPLAYNAME, &collection.display_name),
        (DESCRIPTION, &collection.description),
        (COLOR, &collection.color),
    ];

    let values: Vec<_> = fields
        .into_iter()
        .filter_map(|(name, value)| Some((name, value.as_deref()?)))
        .filter(|(_, value)| !value.is_empty())
        .collect();

    meta_publish(io, dir, &values, random).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use alloc::string::String;

    use io_free::fs::{Fs, FsError};

    use crate::{collection::create::*, coroutine::script::*, path::VdirPath};

    const IO: Io<Fs> = Io::new();

    const DISPLAYNAME_TMP: &str = "root/contacts/displayname.abababababababab.tmp";
    const COLOR_TMP: &str = "root/contacts/color.abababababababab.tmp";

    fn create(
        collection: &VdirCollection,
        steps: &[Step],
    ) -> Result<(), VdirCollectionCreateError> {
        script(vdir_collection_create(IO, collection, &random()), steps)
    }

    #[test]
    fn bare_collection_creates_dir_only() {
        let collection = VdirCollection::from_path("root/contacts");
        let steps = [Ask::dir_create("root/contacts").done()];

        create(&collection, &steps).unwrap();
    }

    #[test]
    fn metadata_collection_writes_marker_files() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: None,
            color: Some("#3366ff".into()),
        };

        let steps = [
            Ask::dir_create("root/contacts").done(),
            Ask::file_create(DISPLAYNAME_TMP).done(),
            Ask::file_write(DISPLAYNAME_TMP, b"Contacts").done(),
            Ask::file_sync(DISPLAYNAME_TMP).done(),
            Ask::file_create(COLOR_TMP).done(),
            Ask::file_write(COLOR_TMP, b"#3366ff").done(),
            Ask::file_sync(COLOR_TMP).done(),
            Ask::rename(DISPLAYNAME_TMP, "root/contacts/displayname").done(),
            Ask::rename(COLOR_TMP, "root/contacts/color").done(),
            Ask::dir_sync("root/contacts").done(),
        ];

        create(&collection, &steps).unwrap();
    }

    #[test]
    fn empty_metadata_fields_are_skipped() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some(String::new()),
            description: None,
            color: None,
        };
        let steps = [Ask::dir_create("root/contacts").done()];

        create(&collection, &steps).unwrap();
    }

    #[test]
    fn a_directory_that_cannot_be_made_fails_naming_it() {
        let collection = VdirCollection::from_path("root/contacts");
        let steps = [Ask::dir_create("root/contacts").fail(FsError::PermissionDenied)];

        let VdirCollectionCreateError::Fs(err) = create(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/contacts");
    }

    #[test]
    fn a_failed_rename_removes_the_temporary_files_left() {
        let collection = VdirCollection {
            path: VdirPath::from("root/contacts"),
            display_name: Some("Contacts".into()),
            description: None,
            color: Some("#3366ff".into()),
        };

        let steps = [
            Ask::dir_create("root/contacts").done(),
            Ask::file_create(DISPLAYNAME_TMP).done(),
            Ask::file_write(DISPLAYNAME_TMP, b"Contacts").done(),
            Ask::file_sync(DISPLAYNAME_TMP).done(),
            Ask::file_create(COLOR_TMP).done(),
            Ask::file_write(COLOR_TMP, b"#3366ff").done(),
            Ask::file_sync(COLOR_TMP).done(),
            Ask::rename(DISPLAYNAME_TMP, "root/contacts/displayname")
                .fail(FsError::PermissionDenied),
            Ask::file_remove(DISPLAYNAME_TMP).done(),
            Ask::file_remove(COLOR_TMP).done(),
        ];

        let VdirCollectionCreateError::Fs(err) = create(&collection, &steps).unwrap_err();
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), DISPLAYNAME_TMP);
    }
}
