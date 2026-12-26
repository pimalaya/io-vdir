//! # Item coroutines
//!
//! Each item coroutine runs on the scripted host: the requests it asks,
//! in order, and what it makes of each reply.

extern crate alloc;

mod scripted;

mod copy {
    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{item::copy::*, path::VdirPath};

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    const STAGED: &str = "root/b/alice.vcf.abababababababab.tmp";

    fn copy(steps: &[Step]) -> Result<(), VdirItemCopyError> {
        let (a, b) = (VdirPath::from("root/a"), VdirPath::from("root/b"));
        let random = random();
        script(vdir_item_copy(IO, &a, &b, "alice", &random), steps)
    }

    #[test]
    fn copies_located_source_through_tmp() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).done(),
            Ask::rename(STAGED, "root/b/alice.vcf").done(),
            Ask::dir_sync("root/b").done(),
        ];

        copy(&steps).unwrap();
    }

    #[test]
    fn a_file_flush_failing_removes_its_tmp_file() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).fail(FsError::PermissionDenied),
            Ask::file_remove(STAGED).done(),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), STAGED);
    }

    #[test]
    fn a_directory_flush_failing_fails_the_copy_naming_the_target() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).done(),
            Ask::rename(STAGED, "root/b/alice.vcf").done(),
            Ask::dir_sync("root/b").fail(FsError::PermissionDenied),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/b");
    }

    #[test]
    fn a_failed_copy_removes_its_tmp_file_and_names_the_source() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).fail(FsError::PermissionDenied),
            Ask::file_remove(STAGED).done(),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/a/alice.vcf");
    }

    #[test]
    fn a_missing_target_fails_the_copy_naming_the_tmp_file() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).fail(FsError::NotFound),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::NotFound), "{err:?}");
        assert_eq!(err.path.as_str(), STAGED);
    }

    #[test]
    fn locate_error_is_forwarded() {
        let steps = [
            Ask::meta("root/a/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/a/alice.ics").fail(FsError::NotFound),
        ];

        let err = copy(&steps).unwrap_err();
        assert!(matches!(err, VdirItemCopyError::Locate(_)), "{err:?}");
    }

    #[test]
    fn a_failed_rename_removes_its_tmp_file() {
        let steps = [
            Ask::meta("root/a/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_create(STAGED).done(),
            Ask::file_copy("root/a/alice.vcf", STAGED).done(),
            Ask::file_sync(STAGED).done(),
            Ask::rename(STAGED, "root/b/alice.vcf").fail(FsError::PermissionDenied),
            Ask::file_remove(STAGED).done(),
        ];

        let err = copy(&steps).unwrap_err();
        let VdirItemCopyError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), STAGED);
    }
}

mod delete {
    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{item::delete::*, path::VdirPath};

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    #[test]
    fn removes_located_item() {
        let contacts = VdirPath::from("root/contacts");
        let steps = [
            Ask::meta("root/contacts/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_remove("root/contacts/alice.vcf").done(),
        ];

        script(vdir_item_delete(IO, &contacts, "alice"), &steps).unwrap();
    }

    #[test]
    fn a_file_gone_after_its_lookup_is_removed() {
        let contacts = VdirPath::from("root/contacts");
        let steps = [
            Ask::meta("root/contacts/alice.vcf").then(Reply::Kind(FsKind::File)),
            Ask::file_remove("root/contacts/alice.vcf").fail(FsError::NotFound),
        ];

        script(vdir_item_delete(IO, &contacts, "alice"), &steps).unwrap();
    }

    #[test]
    fn locate_error_is_forwarded() {
        let contacts = VdirPath::from("root/contacts");
        let steps = [
            Ask::meta("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/contacts/alice.ics").fail(FsError::NotFound),
        ];

        let err = script(vdir_item_delete(IO, &contacts, "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemDeleteError::Locate(_)), "{err:?}");
    }
}

mod get {
    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{
        coroutine::VdirFileMeta,
        item::{VdirItemKind, get::*},
        path::VdirPath,
    };

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    fn contacts() -> VdirPath {
        VdirPath::from("root/contacts")
    }

    #[test]
    fn locates_then_reads_contents() {
        let vcf = "root/contacts/alice.vcf";
        let steps = [
            Ask::meta(vcf).then(Reply::Kind(FsKind::File)),
            Ask::meta(vcf).then(file(11, 1)),
            Ask::file_read(vcf).then(Reply::Bytes(b"BEGIN:VCARD".into())),
        ];

        let item = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap();
        assert_eq!(item.path.as_str(), vcf);
        assert_eq!(item.kind, VdirItemKind::Vcard);
        assert_eq!(item.contents, b"BEGIN:VCARD");
        let meta = VdirFileMeta {
            size: 11,
            mtime_secs: 1,
            ..Default::default()
        };
        assert_eq!(item.meta, meta);
    }

    #[test]
    fn unread_file_returns_error() {
        let vcf = "root/contacts/alice.vcf";
        let steps = [
            Ask::meta(vcf).then(Reply::Kind(FsKind::File)),
            Ask::meta(vcf).then(file(11, 1)),
            Ask::file_read(vcf).fail(FsError::PermissionDenied),
        ];

        let err = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap_err();
        let VdirItemGetError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), vcf);
    }

    #[test]
    fn a_file_gone_before_its_stat_is_unreadable() {
        let vcf = "root/contacts/alice.vcf";
        let steps = [
            Ask::meta(vcf).then(Reply::Kind(FsKind::File)),
            Ask::meta(vcf).fail(FsError::NotFound),
        ];

        let err = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemGetError::Unreadable(path) if path.as_str() == vcf));
    }

    #[test]
    fn locate_error_is_forwarded() {
        let steps = [
            Ask::meta("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/contacts/alice.ics").fail(FsError::NotFound),
        ];

        let err = script(vdir_item_get(IO, &contacts(), "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemGetError::Locate(_)), "{err:?}");
    }
}

mod list {
    use alloc::{collections::BTreeSet, vec::Vec};

    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{
        coroutine::VdirFileMeta,
        item::{VdirItemEntry, VdirItemKind, list::*, read::VdirItemReadError},
        path::VdirPath,
    };

    use crate::scripted::*;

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

    /// The steps of a listing of alice and bob whose read of alice is
    /// refused.
    fn listed_then_alice_refused() -> [Step; 5] {
        [
            Ask::dir_read("root/contacts").then(entries(&[
                ("alice.vcf", FsKind::File),
                ("bob.vcf", FsKind::File),
            ])),
            Ask::meta("root/contacts/alice.vcf").then(file(11, 1)),
            Ask::meta("root/contacts/bob.vcf").then(file(11, 1)),
            Ask::file_read("root/contacts/alice.vcf").fail(FsError::PermissionDenied),
            Ask::file_read("root/contacts/bob.vcf").then(Reply::Bytes(b"BEGIN:VCARD".into())),
        ]
    }

    #[test]
    fn an_item_that_cannot_be_read_fails_the_listing_naming_it() {
        let steps = listed_then_alice_refused();
        let err = script(vdir_item_list_read(IO, &contacts()), &steps[..4]).unwrap_err();

        let VdirItemListError::Read(VdirItemReadError::Fs(err)) = err else {
            panic!("expected a read failure, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), "root/contacts/alice.vcf");
    }

    #[test]
    fn an_item_that_cannot_be_read_is_reported_beside_the_listed_ones() {
        let steps = listed_then_alice_refused();
        let out = script(vdir_item_list_read_readable(IO, &contacts()), &steps).unwrap();

        let ids: Vec<_> = out.items.iter().filter_map(|item| item.id()).collect();
        assert_eq!(ids, ["bob"]);

        let unreadable: Vec<_> = out
            .unreadable
            .iter()
            .map(|(entry, err)| (entry.id.as_str(), matches!(err, FsError::PermissionDenied)))
            .collect();
        assert_eq!(unreadable, [("alice", true)]);
    }

    #[test]
    fn a_listing_and_read_of_a_path_that_is_no_directory_fails_naming_it() {
        let steps = [
            Ask::dir_read("root/contacts").fail(FsError::NotFound),
            Ask::meta("root/contacts").then(Reply::Kind(FsKind::File)),
        ];

        let err = script(vdir_item_list_read(IO, &contacts()), &steps).unwrap_err();
        assert!(
            matches!(&err, VdirItemListError::NotDir(path) if *path == contacts()),
            "{err:?}"
        );

        let err = script(vdir_item_list_read_readable(IO, &contacts()), &steps).unwrap_err();
        assert!(
            matches!(&err, VdirItemListError::NotDir(path) if *path == contacts()),
            "{err:?}"
        );
    }
}

mod locate {
    use alloc::vec::Vec;

    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{
        item::{VdirItemKind, list::*, locate::*},
        path::VdirPath,
    };

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    fn contacts() -> VdirPath {
        VdirPath::from("root/contacts")
    }

    #[test]
    fn found_as_vcard_returns_ok() {
        let steps = [Ask::meta("root/contacts/alice.vcf").then(Reply::Kind(FsKind::File))];

        let out = script(vdir_item_locate(IO, &contacts(), "alice"), &steps).unwrap();
        assert_eq!(out.path.as_str(), "root/contacts/alice.vcf");
        assert_eq!(out.kind, VdirItemKind::Vcard);
    }

    #[test]
    fn found_as_icalendar_after_the_vcard_probe() {
        let steps = [
            Ask::meta("root/contacts/alice.vcf").then(Reply::Kind(FsKind::Dir)),
            Ask::meta("root/contacts/alice.ics").then(Reply::Kind(FsKind::File)),
        ];

        let out = script(vdir_item_locate(IO, &contacts(), "alice"), &steps).unwrap();
        assert_eq!(out.path.as_str(), "root/contacts/alice.ics");
        assert_eq!(out.kind, VdirItemKind::Ical);
    }

    #[test]
    fn not_found_returns_error() {
        let steps = [
            Ask::meta("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/contacts/alice.ics").fail(FsError::PermissionDenied),
        ];

        let err = script(vdir_item_locate(IO, &contacts(), "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemLocateError::NotFound(_)), "{err:?}");
    }

    #[test]
    fn an_interrupted_probe_fails() {
        let steps = [Ask::meta("root/contacts/alice.vcf").fail(FsError::Interrupted)];

        let err = script(vdir_item_locate(IO, &contacts(), "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemLocateError::Fs(err) if err.is_interrupted()));
    }

    #[test]
    fn every_listed_id_is_located() {
        let names = [".alice.vcf", "bob.ics", ".vcf", ".ics", "a.b.vcf"];
        let listed: Vec<_> = names.iter().map(|name| (*name, FsKind::File)).collect();

        let run = host(vdir_item_list(IO, &contacts()), |ask| match ask {
            Ask::DirRead(_) => entries(&listed),
            _ => Reply::Kind(FsKind::File),
        });
        let entries = run.output.unwrap();
        assert!(entries.iter().any(|entry| entry.id == ".alice"));

        for entry in entries {
            let path = entry.path.clone();
            let run = host(vdir_item_locate(IO, &contacts(), &entry.id), |ask| {
                match *ask == Ask::meta(path.as_str()) {
                    true => Reply::Kind(FsKind::File),
                    false => Reply::Fail(FsError::NotFound),
                }
            });
            assert_eq!(run.output.unwrap().path, entry.path, "{entry:?}");
        }
    }

    #[test]
    fn invalid_id_returns_error() {
        for id in ["", "../work/alice", "a/b", "a\0b"] {
            match script(vdir_item_locate(IO, &contacts(), id), &[]) {
                Err(VdirItemLocateError::InvalidId(_)) => {}
                out => panic!("expected InvalidId for {id:?}, got {out:?}"),
            }
        }
    }
}

mod r#move {
    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{item::r#move::*, path::VdirPath};

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    #[test]
    fn moves_located_source_to_target() {
        let (a, b) = (VdirPath::from("root/a"), VdirPath::from("root/b"));
        let steps = [
            Ask::meta("root/a/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/a/alice.ics").then(Reply::Kind(FsKind::File)),
            Ask::rename("root/a/alice.ics", "root/b/alice.ics").done(),
        ];

        script(vdir_item_move(IO, &a, &b, "alice"), &steps).unwrap();
    }

    #[test]
    fn locate_error_is_forwarded() {
        let (a, b) = (VdirPath::from("root/a"), VdirPath::from("root/b"));
        let steps = [
            Ask::meta("root/a/alice.vcf").fail(FsError::NotFound),
            Ask::meta("root/a/alice.ics").fail(FsError::NotFound),
        ];

        let err = script(vdir_item_move(IO, &a, &b, "alice"), &steps).unwrap_err();
        assert!(matches!(err, VdirItemMoveError::Locate(_)), "{err:?}");
    }
}

mod read {
    use alloc::vec::Vec;

    use io_free::io::Io;
    use io_fs::{Fs, FsError};
    use io_vdir::{
        coroutine::VdirFileMeta,
        item::{VdirItemEntry, VdirItemKind, read::*},
        path::VdirPath,
    };

    use crate::scripted::*;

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

    #[test]
    fn a_readable_read_reports_a_vanished_entry_as_not_found() {
        let entries = [entry("alice"), entry("bob")];
        let steps = [
            Ask::file_read("root/contacts/alice.vcf").fail(FsError::NotFound),
            Ask::file_read("root/contacts/bob.vcf").then(Reply::Bytes(b"BEGIN:VCARD".into())),
        ];

        let out = script(vdir_item_read_readable(IO, &entries), &steps).unwrap();
        let ids: Vec<_> = out.items.iter().filter_map(|item| item.id()).collect();
        assert_eq!(ids, ["bob"]);

        let unreadable: Vec<_> = out.unreadable.into_iter().collect();
        assert_eq!(unreadable.len(), 1);
        assert_eq!(unreadable[0].0, entries[0]);
        assert!(matches!(unreadable[0].1, FsError::NotFound));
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

mod store {
    use alloc::vec;

    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_vdir::{
        coroutine::VdirFileMeta,
        item::{VdirItemKind, VdirRandom, store::*},
        path::VdirPath,
    };

    use crate::scripted::*;

    const IO: Io<Fs> = Io::new();

    const TMP: &str = "root/contacts/alice.vcf.abababababababab.tmp";
    const FINAL: &str = "root/contacts/alice.vcf";
    const CONTACTS: &str = "root/contacts";

    /// Stores `BEGIN:VCARD` as `id` into the contacts, as `mode` says,
    /// answered `steps`.
    fn store(
        id: Option<&str>,
        mode: VdirItemStoreMode,
        steps: &[Step],
    ) -> Result<VdirItemStoreOutput, VdirItemStoreError> {
        let contacts = VdirPath::from("root/contacts");
        let random = random();
        let contents = b"BEGIN:VCARD".to_vec();
        let kind = VdirItemKind::Vcard;
        let coroutine = vdir_item_store(IO, &contacts, id, kind, contents, mode, &random);
        script(coroutine, steps)
    }

    /// The steps staging `BEGIN:VCARD` into the temporary file of alice,
    /// flushed.
    fn staging() -> [Step; 3] {
        [
            Ask::file_create(TMP).done(),
            Ask::file_write(TMP, b"BEGIN:VCARD").done(),
            Ask::file_sync(TMP).done(),
        ]
    }

    #[test]
    fn supplied_id_is_staged_flushed_then_renamed_and_its_directory_flushed() {
        let steps = [
            Ask::file_create(TMP).done(),
            Ask::file_write(TMP, b"BEGIN:VCARD").done(),
            Ask::file_sync(TMP).done(),
            Ask::rename(TMP, FINAL).done(),
            Ask::dir_sync(CONTACTS).done(),
        ];

        let out = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap();
        assert_eq!(out.id, "alice");
        assert_eq!(out.path.as_str(), FINAL);
    }

    #[test]
    fn a_file_flush_failing_removes_the_temporary_file() {
        let steps = [
            Ask::file_create(TMP).done(),
            Ask::file_write(TMP, b"BEGIN:VCARD").done(),
            Ask::file_sync(TMP).fail(FsError::PermissionDenied),
            Ask::file_remove(TMP).done(),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), TMP);
    }

    #[test]
    fn an_interrupted_file_flush_leaves_the_temporary_file() {
        let steps = [
            Ask::file_create(TMP).done(),
            Ask::file_write(TMP, b"BEGIN:VCARD").done(),
            Ask::file_sync(TMP).fail(FsError::Interrupted),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(err.is_interrupted(), "{err:?}");
        assert_eq!(err.path.as_str(), TMP);
    }

    #[test]
    fn a_directory_flush_failing_fails_the_store_naming_the_directory() {
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::rename(TMP, FINAL).done(),
            Ask::dir_sync(CONTACTS).fail(FsError::PermissionDenied),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), CONTACTS);
    }

    #[test]
    fn generates_uuid_when_id_missing() {
        let id = "cdcdcdcd-cdcd-4dcd-8dcd-cdcdcdcdcdcd";
        let tmp = format!("root/contacts/{id}.vcf.abababababababab.tmp");
        let path = format!("root/contacts/{id}.vcf");
        let steps = [
            Ask::file_create(&tmp).done(),
            Ask::file_write(&tmp, b"BEGIN:VCARD").done(),
            Ask::file_sync(&tmp).done(),
            Ask::meta(&path).fail(FsError::NotFound),
            Ask::rename(&tmp, &path).done(),
            Ask::dir_sync(CONTACTS).done(),
        ];

        let out = store(None, VdirItemStoreMode::Replace, &steps).unwrap();
        assert_eq!(out.id, id);
        assert_eq!(out.id.chars().nth(14), Some('4'));
        assert!(matches!(out.id.chars().nth(19), Some('8'..='b')));
        assert_eq!(out.path.as_str(), path);
    }

    #[test]
    fn concurrent_stores_stage_on_distinct_names() {
        let stage = |seed: u8| {
            let contacts = VdirPath::from("root/contacts");
            let random = VdirRandom {
                tmp: [seed; 8],
                id: [seed; 16],
            };
            let contents = b"BEGIN:VCARD".to_vec();
            let mode = VdirItemStoreMode::Replace;
            let kind = VdirItemKind::Vcard;
            let coroutine =
                vdir_item_store(IO, &contacts, Some("alice"), kind, contents, mode, &random);
            let run = host(coroutine, |_| Reply::Done);
            run.output.unwrap();
            run.asks[0].clone()
        };

        assert_ne!(stage(1), stage(2));
    }

    #[test]
    fn a_temporary_file_already_there_fails_the_store_naming_it() {
        let steps = [Ask::file_create(TMP).fail(FsError::AlreadyExists)];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::AlreadyExists), "{err:?}");
        assert_eq!(err.path.as_str(), TMP);
    }

    #[test]
    fn a_missing_collection_is_created_and_the_creation_asked_again() {
        let steps = [
            Ask::file_create(TMP).fail(FsError::NotFound),
            Ask::dir_create(CONTACTS).done(),
            Ask::file_create(TMP).done(),
            Ask::file_write(TMP, b"BEGIN:VCARD").done(),
            Ask::file_sync(TMP).done(),
            Ask::rename(TMP, FINAL).done(),
            Ask::dir_sync(CONTACTS).done(),
        ];

        store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap();
    }

    #[test]
    fn a_write_failing_removes_the_temporary_file() {
        let steps = [
            Ask::file_create(TMP).done(),
            Ask::file_write(TMP, b"BEGIN:VCARD").fail(FsError::PermissionDenied),
            Ask::file_remove(TMP).done(),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), TMP);
    }

    #[test]
    fn the_item_reaches_the_host_without_a_copy() {
        let contacts = VdirPath::from("root/contacts");
        let random = random();
        let contents = vec![b'x'; 4096];
        let given = contents.as_ptr();
        let mode = VdirItemStoreMode::Replace;
        let kind = VdirItemKind::Vcard;
        let coroutine =
            vdir_item_store(IO, &contacts, Some("alice"), kind, contents, mode, &random);

        let run = host(coroutine, |_| Reply::Done);
        run.output.unwrap();
        let handed = run.asks.iter().find_map(|ask| match ask {
            Ask::FileWrite(_, bytes) => Some(bytes.as_ptr()),
            _ => None,
        });
        assert_eq!(handed, Some(given), "the bytes were copied");
    }

    #[test]
    fn if_absent_refuses_an_existing_item() {
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::meta(FINAL).then(file(11, 1)),
            Ask::file_remove(TMP).done(),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::IfAbsent, &steps).unwrap_err();
        assert!(matches!(err, VdirItemStoreError::Exists(id) if id == "alice"));
    }

    #[test]
    fn if_absent_stores_a_missing_item() {
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::meta(FINAL).fail(FsError::NotFound),
            Ask::rename(TMP, FINAL).done(),
            Ask::dir_sync(CONTACTS).done(),
        ];

        store(Some("alice"), VdirItemStoreMode::IfAbsent, &steps).unwrap();
    }

    #[test]
    fn if_unchanged_stores_over_the_stat_it_was_given() {
        let read = VdirFileMeta {
            size: 11,
            mtime_secs: 1,
            ..Default::default()
        };
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::meta(FINAL).then(file(11, 1)),
            Ask::rename(TMP, FINAL).done(),
            Ask::dir_sync(CONTACTS).done(),
        ];

        store(Some("alice"), VdirItemStoreMode::IfUnchanged(read), &steps).unwrap();
    }

    #[test]
    fn if_unchanged_refuses_a_changed_or_missing_item() {
        let read = VdirFileMeta {
            size: 11,
            mtime_secs: 1,
            ..Default::default()
        };

        for found in [
            file(11, 2),
            Reply::Fail(FsError::NotFound),
            Reply::Kind(FsKind::Dir),
        ] {
            let [create, write, sync] = staging();
            let steps = [
                create,
                write,
                sync,
                Ask::meta(FINAL).then(found),
                Ask::file_remove(TMP).done(),
            ];

            let err = store(Some("alice"), VdirItemStoreMode::IfUnchanged(read), &steps);
            assert!(
                matches!(err, Err(VdirItemStoreError::Changed(_))),
                "{err:?}"
            );
        }
    }

    #[test]
    fn a_refused_store_keeps_its_cause_when_its_temporary_file_stays() {
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::meta(FINAL).then(file(11, 1)),
            Ask::file_remove(TMP).fail(FsError::PermissionDenied),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::IfAbsent, &steps).unwrap_err();
        assert!(matches!(err, VdirItemStoreError::Exists(_)), "{err:?}");
    }

    #[test]
    fn invalid_id_returns_error() {
        for id in ["", "../work/alice", "a/b", "a\0b"] {
            match store(Some(id), VdirItemStoreMode::Replace, &[]) {
                Err(VdirItemStoreError::InvalidId(_)) => {}
                out => panic!("expected InvalidId for {id:?}, got {out:?}"),
            }
        }
    }

    #[test]
    fn a_minted_id_already_there_fails_the_store_naming_it() {
        let id = "cdcdcdcd-cdcd-4dcd-8dcd-cdcdcdcdcdcd";
        let tmp = format!("root/contacts/{id}.vcf.abababababababab.tmp");
        let path = format!("root/contacts/{id}.vcf");

        for (mode, found) in [
            (VdirItemStoreMode::Replace, file(11, 1)),
            (VdirItemStoreMode::Replace, Reply::Kind(FsKind::Dir)),
            (VdirItemStoreMode::IfAbsent, file(11, 1)),
        ] {
            let steps = [
                Ask::file_create(&tmp).done(),
                Ask::file_write(&tmp, b"BEGIN:VCARD").done(),
                Ask::file_sync(&tmp).done(),
                Ask::meta(&path).then(found),
                Ask::file_remove(&tmp).done(),
            ];

            let err = store(None, mode, &steps).unwrap_err();
            let VdirItemStoreError::Fs(err) = err else {
                panic!("expected a filesystem error, got {err:?}");
            };
            assert!(matches!(err.err, FsError::AlreadyExists), "{err:?}");
            assert_eq!(err.path.as_str(), path);
        }
    }

    #[test]
    fn a_failed_rename_removes_the_temporary_file() {
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::rename(TMP, FINAL).fail(FsError::PermissionDenied),
            Ask::file_remove(TMP).done(),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        assert_eq!(err.path.as_str(), TMP);
    }

    #[test]
    fn an_interrupted_rename_leaves_the_temporary_file() {
        let [create, write, sync] = staging();
        let steps = [
            create,
            write,
            sync,
            Ask::rename(TMP, FINAL).fail(FsError::Interrupted),
        ];

        let err = store(Some("alice"), VdirItemStoreMode::Replace, &steps).unwrap_err();
        let VdirItemStoreError::Fs(err) = err else {
            panic!("expected a filesystem error, got {err:?}");
        };
        assert!(err.is_interrupted(), "{err:?}");
    }
}
