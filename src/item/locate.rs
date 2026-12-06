//! I/O-free coroutine locating a Vdir item file by its ID.
//!
//! Probes `<collection>/<id>.vcf`, then `<collection>/<id>.ics`. An id
//! that is empty, or holds a NUL or a path separator, is refused before
//! any request.
//!
//! # Example
//!
//! ```rust,no_run
//! use io_vdir::{
//!     client::{VdirClient, VdirClientStd},
//!     path::VdirPath,
//! };
//!
//! let mut client = VdirClientStd::new("/tmp/vdir");
//! let contacts = VdirPath::from("/tmp/vdir/contacts");
//! let out = client.item_locate(&contacts, "alice").unwrap();
//!
//! println!("located {} ({:?})", out.path, out.kind);
//! ```

use core::{error::Error, fmt};

use alloc::string::{String, ToString};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, is_file},
    item::{ICS, VCF, VdirItemKind},
    path::{VdirPath, is_stem},
};

/// Failure causes of [`vdir_item_locate`].
#[derive(Clone, Debug)]
pub enum VdirItemLocateError {
    /// No item with the given id exists in the collection.
    NotFound(String),

    /// The given id cannot name an item of the collection.
    InvalidId(String),

    /// A probe was interrupted.
    Fs(VdirFsError),
}

impl fmt::Display for VdirItemLocateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(f, "Vdir item locate failed: item {id} not found"),
            Self::InvalidId(id) => write!(f, "Vdir item locate failed: invalid item id {id:?}"),
            Self::Fs(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl Error for VdirItemLocateError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fs(err) => err.source(),
            _ => None,
        }
    }
}

impl From<VdirFsError> for VdirItemLocateError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Successful output of [`vdir_item_locate`].
#[derive(Clone, Debug)]
pub struct VdirItemLocateOutput {
    /// On-disk path of the located item file.
    pub path: VdirPath,
    /// Kind of the located item, derived from its extension.
    pub kind: VdirItemKind,
}

/// Locates the item `id` inside `collection`: its vCard file when it is
/// a regular file, symbolic links followed, else its iCalendar file.
///
/// A probe failing reads as no file there; only an interruption fails.
pub async fn vdir_item_locate<V: VdirIo>(
    io: Io<V>,
    collection: &VdirPath,
    id: &str,
) -> Result<VdirItemLocateOutput, VdirItemLocateError> {
    if !is_stem(id) {
        return Err(VdirItemLocateError::InvalidId(id.to_string()));
    }

    for (ext, kind) in [(VCF, VdirItemKind::Vcard), (ICS, VdirItemKind::Ical)] {
        let path = collection.join(&format!("{id}.{ext}"));

        if is_file(io, &path).await? {
            return Ok(VdirItemLocateOutput { path, kind });
        }
    }

    Err(VdirItemLocateError::NotFound(id.to_string()))
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use io_free::fs::{Fs, FsError, FsKind};

    use crate::{
        coroutine::script::*,
        item::{list::*, locate::*},
    };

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
