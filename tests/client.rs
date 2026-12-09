//! # Commands
//!
//! The commands on scripted catalogues, blocking and asynchronous: which
//! ones draw random bytes, and how an error chain reads.

extern crate alloc;

mod scripted;

use core::{
    error::Error,
    future::Future,
    pin::pin,
    task::{Context, Poll, Waker},
};

use alloc::{boxed::Box, string::ToString, vec::Vec};

use io_free::{
    fs::{FsError, path::FsKind},
    random::RandomError,
};
use io_vdir::{
    client::{VdirRun, VdirRunAsync, error::VdirClientError},
    collection::VdirCollection,
    coroutine::VdirFsError,
    item::{VdirItemKind, read::VdirItemReadError, store::VdirItemStoreMode},
    path::VdirPath,
};

use crate::scripted::{Ask, Reply};

mod blocking {
    io_free::app! {
        fs: crate::scripted::fs;
        random: crate::scripted::random;
    }
}

mod futures {
    io_free::app_async! {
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

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());

    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut cx) {
            return output;
        }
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

/// The asynchronous commands run the same coroutines, through the same
/// modules, as the blocking ones.
#[test]
fn the_commands_run_as_futures() {
    let mut app = futures::App::new(&());
    app.modules.fs.answer = Box::new(answer);

    let root = VdirPath::from("root");
    let contacts = VdirPath::from("root/contacts");
    assert!(
        block_on(app.vdir_collection_list(&root))
            .unwrap()
            .is_empty()
    );

    let kind = VdirItemKind::Vcard;
    let mode = VdirItemStoreMode::Replace;
    let out = block_on(app.vdir_item_store(&contacts, None, kind, Vec::new(), mode));
    assert_eq!(out.unwrap().id, "cdcdcdcd-cdcd-4dcd-8dcd-cdcdcdcdcdcd");
    assert_eq!(app.modules.random.drawn, 1);
    assert_eq!(app.modules.fs.asks[0], Ask::dir_read("root"));
}

/// Each message of a chain says its own level once: a forwarding
/// variant reads as the error it wraps, a filesystem error names its
/// path and leaves its cause to `source`.
#[test]
fn an_error_chain_says_each_level_once() {
    let fs = VdirFsError::new("/root/a.vcf".to_string(), FsError::NotFound);
    let err = VdirClientError::ItemRead(VdirItemReadError::Fs(fs));
    assert_eq!(
        err.to_string(),
        "Vdir filesystem request on /root/a.vcf failed"
    );
    let source = err.source().unwrap();
    assert_eq!(source.to_string(), "Path not found");
    assert!(source.source().is_none());

    let err = VdirClientError::Random(RandomError::Unavailable);
    assert_eq!(
        err.to_string(),
        "Failed to gather randomness for new file names"
    );
    assert_eq!(
        err.source().unwrap().to_string(),
        "No secure source of random bytes on the host"
    );
}
