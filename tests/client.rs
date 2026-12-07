//! # Client traits
//!
//! A client of its own over the scripted host: which operations draw
//! random bytes, and how an error chain reads.

extern crate alloc;

mod scripted;

use core::{error::Error, future::Future};

use alloc::{boxed::Box, string::ToString, vec::Vec};

use io_free::fs::{FsError, FsKind};
use io_vdir::{
    client::{VdirClient, error::VdirClientError},
    collection::VdirCollection,
    coroutine::VdirFsError,
    item::{VdirItemKind, VdirRandom, read::VdirItemReadError, store::VdirItemStoreMode},
    path::VdirPath,
};

use crate::scripted::{Ask, Reply, host, random};

/// A client of its own, answering every change done, every directory
/// empty and every path but alice's item missing, counting the random
/// bytes it drew.
struct Own {
    root: VdirPath,
    drawn: u32,
    asks: Vec<Ask>,
}

impl VdirClient for Own {
    fn run<F, T, E>(&mut self, coroutine: F) -> Result<T, VdirClientError>
    where
        F: Future<Output = Result<T, E>>,
        VdirClientError: From<E>,
    {
        let run = host(coroutine, |ask| match ask {
            Ask::DirRead(_) => Reply::Entries(Vec::new()),
            Ask::Meta(path) if path.ends_with("/alice.vcf") => Reply::Kind(FsKind::File),
            Ask::Meta(_) => Reply::Fail(FsError::NotFound),
            _ => Reply::Done,
        });
        self.asks.extend(run.asks);
        Ok(run.output?)
    }

    fn root(&self) -> &VdirPath {
        &self.root
    }

    fn random(&mut self) -> Result<VdirRandom, VdirClientError> {
        self.drawn += 1;
        Ok(random())
    }
}

#[test]
fn only_an_operation_writing_a_file_of_its_own_draws_random_bytes() {
    let mut client = Own {
        root: VdirPath::from("root"),
        drawn: 0,
        asks: Vec::new(),
    };

    assert!(client.collection_list().unwrap().is_empty());
    assert_eq!(client.asks, [Ask::dir_read("root")]);

    let contacts = VdirPath::from("root/contacts");
    let work = VdirPath::from("root/work");
    client.item_move(&contacts, &work, "alice").unwrap();
    client.item_delete(&work, "alice").unwrap();
    client.collection_rename(&work, "office").unwrap();
    client.collection_delete(&work).unwrap();
    assert_eq!(client.drawn, 0);

    let kind = VdirItemKind::Vcard;
    let mode = VdirItemStoreMode::Replace;
    let out = client.item_store(&contacts, None, kind, Vec::new(), mode);
    assert_eq!(out.unwrap().id, "cdcdcdcd-cdcd-4dcd-8dcd-cdcdcdcdcdcd");
    assert_eq!(client.drawn, 1);

    client.item_copy(&contacts, &work, "alice").unwrap();
    assert_eq!(client.drawn, 2);

    let mut collection = VdirCollection::from_path(contacts.clone());
    collection.display_name = Some("Contacts".into());
    client.collection_create(&collection).unwrap();
    client.collection_update(&collection).unwrap();
    assert_eq!(client.drawn, 4);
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

    let drawn = FsError::PermissionDenied;
    let err = VdirClientError::Random(Box::new(drawn));
    assert_eq!(
        err.to_string(),
        "Failed to gather randomness for new file names"
    );
    assert_eq!(
        err.source().unwrap().to_string(),
        "Permission denied on path"
    );
}
