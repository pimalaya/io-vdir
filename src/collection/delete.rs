//! I/O-free coroutine deleting a Vdir collection and all its contents.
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
//! client.collection_delete(&VdirPath::from("/tmp/vdir/contacts")).unwrap();
//! ```

use io_free::io::Io;
use thiserror::Error;

use crate::{
    coroutine::{VdirFsError, VdirIo, at},
    path::VdirPath,
};

/// Failure causes of [`vdir_collection_delete`].
#[derive(Clone, Debug, Error)]
pub enum VdirCollectionDeleteError {
    /// The removal of the collection directory failed, a missing one
    /// included.
    #[error(transparent)]
    Fs(#[from] VdirFsError),
}

/// Removes the collection directory `path` with everything inside.
pub async fn vdir_collection_delete<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
) -> Result<(), VdirCollectionDeleteError> {
    io.dir_remove(path.as_str(), true).await.map_err(at(path))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use io_free::fs::{Fs, FsError};

    use crate::{collection::delete::*, coroutine::script::*};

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
