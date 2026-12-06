//! I/O-free coroutine renaming a Vdir collection directory.
//!
//! A new name that is empty, starts with a dot, or holds a NUL or a
//! path separator is refused before any request.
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
//! let path = VdirPath::from("/tmp/vdir/contacts");
//! client.collection_rename(&path, "people").unwrap();
//! ```

use core::{error::Error, fmt};

use alloc::string::{String, ToString};

use io_free::io::Io;

use crate::{
    coroutine::{VdirFsError, VdirIo, rename},
    path::{VdirPath, is_name},
};

/// Failure causes of [`vdir_collection_rename`].
#[derive(Clone, Debug)]
pub enum VdirCollectionRenameError {
    /// The new name cannot name a collection next to the renamed one.
    InvalidName(String),

    /// The rename failed.
    Fs(VdirFsError),
}

impl fmt::Display for VdirCollectionRenameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(name) => {
                write!(
                    f,
                    "Vdir collection rename failed: invalid collection name {name:?}"
                )
            }
            Self::Fs(err) => fmt::Display::fmt(err, f),
        }
    }
}

impl Error for VdirCollectionRenameError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidName(_) => None,
            Self::Fs(err) => err.source(),
        }
    }
}

impl From<VdirFsError> for VdirCollectionRenameError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Renames the collection at `path` to `name`, keeping the same parent
/// directory.
pub async fn vdir_collection_rename<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
    name: &str,
) -> Result<(), VdirCollectionRenameError> {
    if !is_name(name) {
        let err = VdirCollectionRenameError::InvalidName(name.to_string());
        return Err(err);
    }

    rename(io, path, &path.with_file_name(name)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use io_free::fs::Fs;

    use crate::{collection::rename::*, coroutine::script::*};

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
