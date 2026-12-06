//! I/O-free coroutine writing a Vdir item under a collection.
//!
//! The coroutine is given a [`VdirRandom`] before it runs: its `tmp`
//! bytes name the temporary file, and its `id` bytes, formatted as a
//! UUIDv4 string, name the item when no id is supplied. The item is
//! written to `<collection>/<id>.<ext>.<random>.tmp` first and flushed,
//! then renamed onto `<collection>/<id>.<ext>` and the collection
//! flushed, so a store reported done survives a power cut. Use the same
//! coroutine for create and update.
//!
//! By default any existing file at the final path is replaced;
//! [`VdirItemStoreMode`] makes the store conditional instead. A minted id
//! is new: anything already under its name fails the store, whatever the
//! mode, so bytes reused from an earlier store never replace its item.
//!
//! A supplied id that is empty, or holds a NUL or a path separator,
//! is refused before any request.
//!
//! # Example
//!
//! ```rust,no_run
//! use io_vdir::{
//!     client::{VdirClient, VdirClientStd},
//!     item::{VdirItemKind, store::VdirItemStoreMode},
//!     path::VdirPath,
//! };
//!
//! let mut client = VdirClientStd::new("/tmp/vdir");
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! let bytes = b"BEGIN:VCARD\r\nFN:Alice\r\nEND:VCARD\r\n".to_vec();
//! let mode = VdirItemStoreMode::Replace;
//! let out = client
//!     .item_store(&contacts, None, VdirItemKind::Vcard, bytes, mode)
//!     .unwrap();
//!
//! println!("stored {} at {}", out.id, out.path);
//! ```

use core::{error::Error, fmt};

use alloc::{
    string::{String, ToString},
    vec::Vec,
};

use io_free::io::Io;
use log::debug;

use crate::{
    coroutine::{
        VdirFileMeta, VdirFsError, VdirIo, dir_sync, file_meta, path_free, tmp_create, tmp_discard,
        tmp_rename, tmp_sync, tmp_write,
    },
    item::{UUID_LEN, VdirItemKind, VdirRandom, build_paths, push_hex},
    path::{VdirPath, is_stem},
};

/// Failure causes of [`vdir_item_store`].
#[derive(Clone, Debug)]
pub enum VdirItemStoreError {
    /// The supplied id cannot name an item of the collection.
    InvalidId(String),

    /// An item is already stored under the id.
    Exists(String),

    /// The item changed, or is gone, since the caller read it.
    Changed(String),

    /// A filesystem request of the store failed.
    Fs(VdirFsError),
}

impl fmt::Display for VdirItemStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidId(id) => write!(f, "Vdir item store failed: invalid item id {id:?}"),
            Self::Exists(id) => write!(f, "Vdir item store failed: item {id} already exists"),
            Self::Changed(id) => {
                write!(
                    f,
                    "Vdir item store failed: item {id} changed since it was read"
                )
            }
            Self::Fs(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl Error for VdirItemStoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fs(err) => err.source(),
            _ => None,
        }
    }
}

impl From<VdirFsError> for VdirItemStoreError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Successful output of [`vdir_item_store`].
#[derive(Clone, Debug)]
pub struct VdirItemStoreOutput {
    /// Id of the stored item, reused from the caller or freshly
    /// minted as a UUIDv4.
    pub id: String,
    /// Final on-disk path of the stored item file.
    pub path: VdirPath,
}

/// What a [`vdir_item_store`] does about an item already stored under
/// the id.
///
/// A condition is checked right before the rename. The format has no
/// lock, so a writer slipping in between the two is not seen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum VdirItemStoreMode {
    /// Replaces it, whatever it holds.
    #[default]
    Replace,
    /// Fails with [`VdirItemStoreError::Exists`].
    IfAbsent,
    /// Replaces it while its file still has this stat, and fails with
    /// [`VdirItemStoreError::Changed`] otherwise.
    IfUnchanged(VdirFileMeta),
}

/// Writes `contents` as an item of `kind` under `collection`, as `mode`
/// says, its temporary file named after `random`, and its id too when
/// `id` is `None`.
///
/// The temporary file is first created empty, only when none is there,
/// a missing collection directory created then (once), and the contents
/// written into it, handed to the host without a copy, then flushed; a
/// write or a flush failing removes it. The final name is stat'd next
/// when the id was minted, whatever the mode, or the store is
/// conditional: a minted id is new, so anything under its name fails the
/// store with
/// [`FsError::AlreadyExists`](io_free::fs::FsError::AlreadyExists) naming
/// it, and a refused store removes the temporary file. The rename then
/// publishes the item, a rename failing removing the temporary file, and
/// `collection` is flushed last: that flush failing fails the store
/// naming `collection`, the item in place. Each store needs a `random`
/// given to no other operation.
pub async fn vdir_item_store<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
    id: Option<&str>,
    kind: VdirItemKind,
    contents: Vec<u8>,
    mode: VdirItemStoreMode,
    random: &VdirRandom,
) -> Result<VdirItemStoreOutput, VdirItemStoreError> {
    let minted = id.is_none();
    let id = match id {
        Some(id) if !is_stem(id) => return Err(VdirItemStoreError::InvalidId(id.to_string())),
        Some(id) => id.to_string(),
        None => uuid_v4(random.id),
    };

    let (tmp_path, final_path) = build_paths(collection, &id, kind, random.tmp);

    tmp_create(io, Some(collection), &tmp_path).await?;
    tmp_write(io, &tmp_path, contents).await?;
    tmp_sync(io, &tmp_path).await?;

    if let Some(err) = refusal(io, &final_path, &id, minted, mode).await? {
        tmp_discard(io, &tmp_path).await?;
        return Err(err);
    }

    tmp_rename(io, &tmp_path, &final_path).await?;
    dir_sync(io, collection).await?;

    debug!("stored item {id} at {final_path}");
    Ok(VdirItemStoreOutput {
        id,
        path: final_path,
    })
}

/// Why the store of `id` at `path` is refused, if it is: a `minted` id
/// with anything under its name, or a `mode` whose condition does not
/// hold. Only an interruption fails.
async fn refusal<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
    id: &str,
    minted: bool,
    mode: VdirItemStoreMode,
) -> Result<Option<VdirItemStoreError>, VdirFsError> {
    let found = if minted {
        match path_free(io, path).await {
            Ok(()) => None,
            Err(err) if err.is_interrupted() => return Err(err),
            Err(err) => return Ok(Some(err.into())),
        }
    } else if mode == VdirItemStoreMode::Replace {
        return Ok(None);
    } else {
        file_meta(io, path).await?
    };

    Ok(match mode {
        VdirItemStoreMode::IfAbsent if found.is_some() => {
            Some(VdirItemStoreError::Exists(id.to_string()))
        }
        VdirItemStoreMode::IfUnchanged(meta) if found != Some(meta) => {
            Some(VdirItemStoreError::Changed(id.to_string()))
        }
        _ => None,
    })
}

/// Formats 16 raw bytes as a canonical UUIDv4 string, stamping the
/// RFC 4122 version (4) and variant (10x) bits.
fn uuid_v4(mut bytes: [u8; UUID_LEN]) -> String {
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    let mut id = String::with_capacity(36);
    let groups: [&[u8]; 5] = [
        &bytes[0..4],
        &bytes[4..6],
        &bytes[6..8],
        &bytes[8..10],
        &bytes[10..16],
    ];

    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            id.push('-');
        }
        push_hex(&mut id, group);
    }

    id
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{coroutine::script::*, item::store::*};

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
        let contents = alloc::vec![b'x'; 4096];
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
