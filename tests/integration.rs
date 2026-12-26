//! # End-to-end flow
//!
//! Runs every `VdirRun` command on a catalogue over io-fs-std's filesystem
//! module and io-random-std's random module, in a freshly created tempdir.

use std::{collections::BTreeSet, fs, path::Path};

use env_logger::try_init;
use io_free::{app, run::Run};
use io_fs::FsError;
use io_vdir::{
    client::{VdirRun, error::VdirClientError},
    collection::VdirCollection,
    item::{
        VdirItem, VdirItemEntry, VdirItemKind, VdirRandom, list::VdirItemListError,
        read::VdirItemReadError, store::*,
    },
    path::VdirPath,
};
use tempfile::{TempDir, tempdir};

const REPLACE: VdirItemStoreMode = VdirItemStoreMode::Replace;

app! {
    fs: io_fs_std;
    random: io_random_std;
}

#[test]
fn end_to_end() {
    let _ = try_init();

    let dir = tempdir().expect("create tempdir");
    let root = VdirPath::new(dir.path().to_string_lossy().into_owned());
    let mut app = App::new(&());

    let collections = app
        .vdir_collection_list(&root)
        .expect("list collections (baseline)");
    assert!(collections.is_empty(), "root should be empty initially");

    let contacts = VdirCollection {
        path: root.join("contacts"),
        display_name: Some("Contacts".into()),
        description: Some("Personal contacts".into()),
        color: Some("#3366ff".into()),
    };
    let work = VdirCollection {
        path: root.join("work"),
        display_name: None,
        description: None,
        color: None,
    };

    app.vdir_collection_create(&contacts)
        .expect("create contacts");
    app.vdir_collection_create(&work).expect("create work");

    assert!(Path::new(contacts.path.as_str()).is_dir());
    assert!(Path::new(work.path.as_str()).is_dir());

    let listed = app.vdir_collection_list(&root).expect("list collections");
    assert_eq!(listed.len(), 2);
    assert!(
        listed.contains(&contacts),
        "expected contacts in {listed:?}"
    );
    assert!(listed.contains(&work), "expected work in {listed:?}");

    let mut work_updated = work.clone();
    work_updated.display_name = Some("Work".into());
    work_updated.color = Some("#cc3300".into());
    app.vdir_collection_update(&work_updated)
        .expect("update work");

    let listed = app.vdir_collection_list(&root).expect("relist collections");
    let work_back = listed
        .iter()
        .find(|c| c.path == work.path)
        .expect("work present");
    assert_eq!(work_back.display_name.as_deref(), Some("Work"));
    assert_eq!(work_back.color.as_deref(), Some("#cc3300"));

    let out_a = app
        .vdir_item_store(
            &contacts.path,
            Some("alice"),
            VdirItemKind::Vcard,
            b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Alice\r\nEND:VCARD\r\n".to_vec(),
            REPLACE,
        )
        .expect("store alice");
    let (id_a, path_a) = (out_a.id, out_a.path);
    assert_eq!(id_a, "alice");
    assert!(path_a.as_str().ends_with("/contacts/alice.vcf"));
    assert!(Path::new(path_a.as_str()).is_file());

    let out_b = app
        .vdir_item_store(
            &contacts.path,
            None,
            VdirItemKind::Vcard,
            b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Bob\r\nEND:VCARD\r\n".to_vec(),
            REPLACE,
        )
        .expect("store bob");
    let (id_b, path_b) = (out_b.id, out_b.path);
    assert_eq!(id_b.len(), 36, "expected a UUIDv4 string, got {id_b}");
    assert!(Path::new(path_b.as_str()).is_file());

    let items = app.vdir_item_list_read(&contacts.path).expect("list items");
    assert_eq!(items.len(), 2);

    let located = app
        .vdir_item_locate(&contacts.path, "alice")
        .expect("locate alice");
    assert_eq!(located.path, path_a);
    assert!(matches!(located.kind, VdirItemKind::Vcard));

    let alice = app
        .vdir_item_get(&contacts.path, "alice")
        .expect("get alice");
    assert_eq!(alice.path, path_a);
    assert!(matches!(alice.kind, VdirItemKind::Vcard));
    assert!(alice.contents.starts_with(b"BEGIN:VCARD"));

    app.vdir_item_store(
        &contacts.path,
        Some("alice"),
        VdirItemKind::Vcard,
        b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Alice Smith\r\nEND:VCARD\r\n".to_vec(),
        REPLACE,
    )
    .expect("overwrite alice");
    let alice = app
        .vdir_item_get(&contacts.path, "alice")
        .expect("re-get alice");
    assert!(alice.contents.windows(11).any(|w| w == b"FN:Alice Sm"));

    app.vdir_item_copy(&contacts.path, &work.path, "alice")
        .expect("copy alice");
    let items = app.vdir_item_list_read(&work.path).expect("list work");
    assert_eq!(items.len(), 1);
    assert_eq!(
        file_names(&work.path),
        ["alice.vcf", "color", "displayname"],
        "the copy must leave no staged file behind",
    );

    app.vdir_item_move(&contacts.path, &work.path, &id_b)
        .expect("move bob");
    let items = app.vdir_item_list_read(&work.path).expect("relist work");
    assert_eq!(items.len(), 2);
    let items = app
        .vdir_item_list_read(&contacts.path)
        .expect("relist contacts");
    assert_eq!(items.len(), 1, "contacts should only carry alice");

    app.vdir_item_delete(&contacts.path, "alice")
        .expect("delete alice");
    let items = app
        .vdir_item_list_read(&contacts.path)
        .expect("list after delete");
    assert!(items.is_empty());

    app.vdir_collection_rename(&work.path, "archive")
        .expect("rename work");
    let archive_path = root.join("archive");
    assert!(Path::new(archive_path.as_str()).is_dir());

    app.vdir_collection_delete(&contacts.path)
        .expect("delete contacts");
    let listed = app.vdir_collection_list(&root).expect("final list");
    assert_eq!(listed.len(), 1);
    assert!(listed.iter().any(|c| c.path == archive_path));
}

#[cfg(unix)]
#[test]
fn unreadable_item_fails_the_listing() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempdir().expect("create tempdir");
    let (mut app, contacts) = seeded(&dir, &["alice", "bob"]);

    let alice = contacts.join("alice.vcf");
    fs::set_permissions(alice.as_str(), fs::Permissions::from_mode(0o000)).expect("lock alice");

    if fs::read(alice.as_str()).is_ok() {
        return;
    }

    match app.vdir_item_list_read(&contacts) {
        Err(VdirClientError::ItemList(VdirItemListError::Read(VdirItemReadError::Fs(err)))) => {
            assert_eq!(err.path, alice);
            assert!(matches!(err.err, FsError::PermissionDenied), "{err:?}");
        }
        other => panic!("expected a read failure, got {other:?}"),
    }

    let out = app
        .vdir_item_list_read_readable(&contacts)
        .expect("list readable items");
    assert_eq!(ids(&out.items), ["bob"]);

    let unreadable: Vec<_> = out
        .unreadable
        .iter()
        .map(|(entry, err)| (entry.id.as_str(), matches!(err, FsError::PermissionDenied)))
        .collect();
    assert_eq!(unreadable, [("alice", true)]);
}

/// A name that is not UTF-8 comes with U+FFFD for the bytes it lost, and no
/// request reaches it: it is neither a collection nor an item. A name
/// really holding that character is one like another.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_is_left_out_of_a_listing() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let dir = tempdir().expect("create tempdir");
    let (mut app, work) = seeded(&dir, &["alice"]);
    let root = VdirPath::new(dir.path().to_string_lossy().into_owned());

    fs::create_dir(dir.path().join(OsStr::from_bytes(b"bk\xe9"))).unwrap();
    for name in [&b"\xe9.vcf"[..], b"\xe9.ics"] {
        let path = Path::new(work.as_str()).join(OsStr::from_bytes(name));
        fs::write(path, "lost").unwrap();
    }

    let mut paths = || {
        let listed = app.vdir_collection_list(&root).unwrap();
        Vec::from_iter(listed.into_iter().map(|collection| collection.path))
    };
    assert_eq!(paths(), std::slice::from_ref(&work));

    let named = root.join("bk\u{FFFD}");
    fs::create_dir(named.as_str()).unwrap();
    assert_eq!(paths(), [named, work.clone()]);

    let listed = app.vdir_item_list_read_readable(&work).unwrap();
    assert_eq!(ids(&listed.items), ["alice"]);
    assert!(listed.unreadable.is_empty());
}

#[test]
fn vanished_item_is_skipped() {
    let dir = tempdir().expect("create tempdir");
    let (mut app, contacts) = seeded(&dir, &["alice", "bob"]);

    let entries = listed(&mut app, &contacts);
    fs::remove_file(contacts.join("alice.vcf").as_str()).expect("remove alice");

    let items = app.vdir_item_read(&entries).expect("read items");
    assert_eq!(ids(&items), ["bob"]);

    let out = app
        .vdir_item_read_readable(&entries)
        .expect("read readable items");
    assert_eq!(ids(&out.items), ["bob"]);

    let unreadable: Vec<_> = out
        .unreadable
        .iter()
        .map(|(entry, err)| (entry.id.as_str(), matches!(err, FsError::NotFound)))
        .collect();
    assert_eq!(unreadable, [("alice", true)]);
}

#[test]
fn conditional_stores_check_the_item_on_disk() {
    let dir = tempdir().expect("create tempdir");
    let root = VdirPath::new(dir.path().to_string_lossy().into_owned());
    let mut app = App::new(&());

    let contacts = root.join("contacts");
    let store = |app: &mut App<'_>, mode, contents: &[u8]| {
        let kind = VdirItemKind::Vcard;
        app.vdir_item_store(&contacts, Some("alice"), kind, contents.to_vec(), mode)
    };

    store(&mut app, VdirItemStoreMode::IfAbsent, b"first").expect("create alice");
    let err =
        store(&mut app, VdirItemStoreMode::IfAbsent, b"second").expect_err("create alice twice");
    assert!(matches!(
        err,
        VdirClientError::ItemStore(VdirItemStoreError::Exists(_))
    ));

    let read = app.vdir_item_get(&contacts, "alice").expect("get alice");
    assert_eq!(read.contents, b"first");

    store(&mut app, VdirItemStoreMode::Replace, b"someone else").expect("replace alice");

    let mode = VdirItemStoreMode::IfUnchanged(read.meta);
    let err = store(&mut app, mode, b"mine").expect_err("stale store");
    assert!(matches!(
        err,
        VdirClientError::ItemStore(VdirItemStoreError::Changed(_))
    ));

    let read = app.vdir_item_get(&contacts, "alice").expect("get alice");
    assert_eq!(read.contents, b"someone else");
    assert_eq!(file_names(&contacts), ["alice.vcf"]);

    let mode = VdirItemStoreMode::IfUnchanged(read.meta);
    store(&mut app, mode, b"mine").expect("fresh store");
    let read = app.vdir_item_get(&contacts, "alice").expect("get alice");
    assert_eq!(read.contents, b"mine");
}

/// Builds a catalogue over `dir` with the given vCards in `contacts`, a
/// collection the first store creates.
fn seeded(dir: &TempDir, ids: &[&str]) -> (App<'static>, VdirPath) {
    let root = VdirPath::new(dir.path().to_string_lossy().into_owned());
    let mut app = App::new(&());
    let contacts = root.join("contacts");

    for id in ids {
        app.vdir_item_store(
            &contacts,
            Some(id),
            VdirItemKind::Vcard,
            format!("BEGIN:VCARD\r\nFN:{id}\r\nEND:VCARD\r\n").into_bytes(),
            REPLACE,
        )
        .expect("store item");
    }

    (app, contacts)
}

/// The entries of `collection`, in their listing order.
fn listed(app: &mut App<'_>, collection: &VdirPath) -> Vec<VdirItemEntry> {
    let entries = app.vdir_item_list(collection).expect("list entries");
    entries.into_iter().collect()
}

fn ids(items: &BTreeSet<VdirItem>) -> Vec<&str> {
    items.iter().filter_map(VdirItem::id).collect()
}

fn file_names(dir: &VdirPath) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir.as_str())
        .expect("read dir")
        .map(|entry| entry.expect("dir entry").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[cfg(unix)]
#[test]
fn a_metadata_tmp_symlink_is_never_written_through() {
    use std::os::unix::fs::symlink;

    use io_vdir::collection::update::*;

    let dir = tempdir().expect("create tempdir");
    let (mut app, work) = seeded(&dir, &["alice"]);
    let alice = work.join("alice.vcf");
    let before = fs::read(alice.as_str()).unwrap();

    let root = VdirPath::new(dir.path().to_string_lossy().into_owned());
    let contacts = root.join("contacts");
    fs::create_dir_all(contacts.as_str()).expect("create a collection");
    let tmp = contacts.join("displayname.0101010101010101.tmp");
    symlink(alice.as_str(), tmp.as_str()).expect("link");

    let mut collection = VdirCollection::from_path(contacts.clone());
    collection.display_name = Some("Contacts".into());
    let random = VdirRandom {
        tmp: [1; 8],
        id: [2; 16],
    };
    let updated = app.run(|io| vdir_collection_update(io, &collection, &random));

    match updated {
        Err(VdirCollectionUpdateError::Fs(err)) => {
            assert_eq!(err.path, tmp);
            assert!(matches!(err.err, FsError::AlreadyExists), "{err:?}");
        }
        other => panic!("expected the temporary name to be taken, got {other:?}"),
    }

    assert_eq!(fs::read(alice.as_str()).unwrap(), before);
    assert!(!Path::new(contacts.join("displayname").as_str()).exists());
}

#[test]
fn concurrent_metadata_updates_stage_on_distinct_files() {
    use core::pin::pin;

    use io_free::{
        app::Serve,
        buffer::ReadBufferNone,
        io::Io,
        pump::{Pump, PumpState},
    };
    use io_fs::{Fs, FsYield};
    use io_fs_std::FsHostStd;
    use io_vdir::collection::update::vdir_collection_update;

    let dir = tempdir().expect("create tempdir");
    let root = VdirPath::new(dir.path().to_string_lossy().into_owned());
    let mut app = App::new(&());
    let contacts = root.join("contacts");
    fs::create_dir_all(contacts.as_str()).expect("create a collection");

    let mut mine = VdirCollection::from_path(contacts.clone());
    mine.display_name = Some("Mine".into());
    let mut theirs = VdirCollection::from_path(contacts.clone());
    theirs.display_name = Some("Theirs".into());

    let random = VdirRandom {
        tmp: [1; 8],
        id: [2; 16],
    };
    let mut host = FsHostStd::new();
    let coroutine = pin!(vdir_collection_update(Io::<Fs>::new(), &mine, &random));
    let mut buffer = ReadBufferNone::default();
    let mut pump = Pump::<Fs, _, _>::new(coroutine, &mut buffer);
    let mut other = None;

    let out = loop {
        match pump.resume() {
            PumpState::Complete(out) => break out,
            PumpState::Yielded { request, answer } => {
                if other.is_none() && matches!(request, FsYield::PathRename(_)) {
                    other = Some(app.vdir_collection_update(&theirs));
                }
                Serve::<Fs, Fs>::serve(&mut host, request, answer)
            }
        }
    };

    out.expect("mine is published");
    other.expect("theirs ran").expect("theirs is published");
    let published = fs::read(contacts.join("displayname").as_str()).unwrap();
    assert_eq!(published, b"Mine");
    assert_eq!(file_names(&contacts), ["displayname"]);
}
