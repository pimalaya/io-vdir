//! # Commands
//!
//! Which commands draw random bytes, on a blocking catalogue over the
//! scripted modules (owner question Q1 of the two-level-tests change).

extern crate alloc;

mod scripted;

use alloc::{boxed::Box, vec::Vec};

use io_fs::{FsError, path::FsKind};
use io_vdir::{
    client::VdirRun,
    collection::VdirCollection,
    item::{VdirItemKind, store::VdirItemStoreMode},
    path::VdirPath,
};

use crate::scripted::{Ask, Reply};

mod blocking {
    use io_free::app;

    app! {
        fs: crate::scripted::fs;
        random: crate::scripted::random;
    }
}

/// Answers every change done, every directory empty and every path but
/// alice's item missing.
fn answer(ask: &Ask) -> Reply {
    match ask {
        Ask::DirRead(_) => Reply::Entries(Vec::new()),
        Ask::Meta(path) if path.ends_with("/alice.vcf") => Reply::Kind(FsKind::File),
        Ask::Meta(_) => Reply::Fail(FsError::NotFound),
        _ => Reply::Done,
    }
}

#[test]
fn only_an_operation_writing_a_file_of_its_own_draws_random_bytes() {
    let mut app = blocking::App::new(&());
    app.modules.fs.answer = Box::new(answer);

    let root = VdirPath::from("root");
    assert!(app.vdir_collection_list(&root).unwrap().is_empty());
    assert_eq!(app.modules.fs.asks, [Ask::dir_read("root")]);

    let contacts = VdirPath::from("root/contacts");
    let work = VdirPath::from("root/work");
    app.vdir_item_move(&contacts, &work, "alice").unwrap();
    app.vdir_item_delete(&work, "alice").unwrap();
    app.vdir_collection_rename(&work, "office").unwrap();
    app.vdir_collection_delete(&work).unwrap();
    assert_eq!(app.modules.random.drawn, 0);

    let kind = VdirItemKind::Vcard;
    let mode = VdirItemStoreMode::Replace;
    let out = app.vdir_item_store(&contacts, None, kind, Vec::new(), mode);
    assert_eq!(out.unwrap().id, "cdcdcdcd-cdcd-4dcd-8dcd-cdcdcdcdcdcd");
    assert_eq!(app.modules.random.drawn, 1);

    app.vdir_item_copy(&contacts, &work, "alice").unwrap();
    assert_eq!(app.modules.random.drawn, 2);

    let mut collection = VdirCollection::from_path(contacts.clone());
    collection.display_name = Some("Contacts".into());
    app.vdir_collection_create(&collection).unwrap();
    app.vdir_collection_update(&collection).unwrap();
    assert_eq!(app.modules.random.drawn, 4);
}
