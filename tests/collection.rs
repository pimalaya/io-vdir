//! # Collection coroutines
//!
//! Each collection coroutine runs on the scripted host: the requests it
//! asks, in order, and what it makes of each reply.

extern crate alloc;

mod scripted;

mod create {
    use alloc::string::String;

    use io_free::{
        fs::{Fs, FsError},
        io::Io,
    };
    use io_vdir::{
        collection::{VdirCollection, create::*},
        path::VdirPath,
    };

    use crate::scripted::*;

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

mod delete {
    use io_free::{
        fs::{Fs, FsError},
        io::Io,
    };
    use io_vdir::{collection::delete::*, path::VdirPath};

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    #[test]
    fn removes_collection_directory() {
        let path = VdirPath::from("root/contacts");
        let steps = [Ask::dir_remove("root/contacts").done()];

        script(vdir_collection_delete(IO, &path), &steps).unwrap();
    }

    #[test]
    fn a_missing_collection_fails_naming_it() {
        let path = VdirPath::from("root/contacts");
        let steps = [Ask::dir_remove("root/contacts").fail(FsError::NotFound)];

        let VdirCollectionDeleteError::Fs(err) =
            script(vdir_collection_delete(IO, &path), &steps).unwrap_err();
        assert!(matches!(err.err, FsError::NotFound), "{err:?}");
        assert_eq!(err.path, path);
    }
}

mod list {
    use io_free::{
        fs::{Fs, FsError, path::FsKind},
        io::Io,
    };
    use io_vdir::{collection::list::*, path::VdirPath};

    use crate::scripted::*;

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

mod rename {
    use io_free::{fs::Fs, io::Io};
    use io_vdir::{collection::rename::*, path::VdirPath};

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    #[test]
    fn renames_within_same_parent() {
        let path = VdirPath::from("root/contacts");
        let steps = [Ask::rename("root/contacts", "root/people").done()];

        script(vdir_collection_rename(IO, &path, "people"), &steps).unwrap();
    }

    #[test]
    fn invalid_name_returns_error() {
        let path = VdirPath::from("root/contacts");

        for name in ["", ".people", "..", "../people", "a/b", "a\0b"] {
            match script(vdir_collection_rename(IO, &path, name), &[]) {
                Err(VdirCollectionRenameError::InvalidName(_)) => {}
                out => panic!("expected InvalidName for {name:?}, got {out:?}"),
            }
        }
    }
}

mod update {
    use io_free::{
        fs::{Fs, FsError},
        io::Io,
    };
    use io_vdir::{
        collection::{VdirCollection, update::*},
        path::VdirPath,
    };

    use crate::scripted::*;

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
