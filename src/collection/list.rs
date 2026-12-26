//! # Collection list
//!
//! I/O-free coroutine listing every Vdir collection directly under a
//! root directory.
//!
//! A collection is any subdirectory of the root whose name does not
//! start with a dot; existing `displayname`, `description` and `color`
//! marker files are loaded to populate the corresponding optional
//! fields.
//!
//! ## Example
//!
//! ```rust,no_run
//! # #[cfg(feature = "client")]
//! # {
//! use io_free::app;
//! use io_vdir::{client::VdirRun, path::VdirPath};
//!
//! app! {
//!     fs: io_fs_std;
//!     random: io_random_std;
//! }
//!
//! let mut app = App::new(&());
//! let root = VdirPath::from("/tmp/vdir");
//! let collections = app.vdir_collection_list(&root).unwrap();
//!
//! println!("found {} collections", collections.len());
//! # }
//! ```

use core::{error::Error, fmt};

use alloc::{
    collections::BTreeSet,
    string::{String, ToString},
};

use io_free::io::Io;
use io_fs::{FsAsk, FsError, path::FsKind};
use log::{debug, trace};

use crate::{
    collection::{COLOR, DESCRIPTION, DISPLAYNAME, VdirCollection},
    coroutine::{VdirFsError, VdirIo, at, dir_entries, is_file},
    path::VdirPath,
};

/// Failure causes of [`vdir_collection_list`].
#[derive(Clone, Debug)]
pub enum VdirCollectionListError {
    /// The root could not be listed, or a metadata file read.
    Fs(VdirFsError),

    /// Something else than a directory is at the root.
    NotDir(VdirPath),
}

impl fmt::Display for VdirCollectionListError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Fs(err) => fmt::Display::fmt(err, f),
            Self::NotDir(path) => {
                write!(
                    f,
                    "Vdir collection list failed: root {path} is no directory"
                )
            }
        }
    }
}

impl Error for VdirCollectionListError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Fs(err) => err.source(),
            Self::NotDir(_) => None,
        }
    }
}

impl From<VdirFsError> for VdirCollectionListError {
    fn from(err: VdirFsError) -> Self {
        Self::Fs(err)
    }
}

/// Lists every collection directly under `root`, metadata loaded.
///
/// A missing root lists nothing, and anything else than a directory
/// there, symbolic links followed, fails with
/// [`VdirCollectionListError::NotDir`]. An entry is a collection when it
/// is a directory, symbolic links followed, and its name does not start
/// with a dot. A name that is not UTF-8 comes with U+FFFD for the bytes it
/// lost, which no request reaches: one holding that character is asked
/// for, and left out when no directory answers to it.
///
/// A metadata file is read when it is a regular file: a missing one, or
/// anything else under its name, gives no value, and so does one holding
/// only white space; one that cannot be read fails the listing naming it.
pub async fn vdir_collection_list<V: VdirIo>(
    io: Io<V>,
    root: &VdirPath,
) -> Result<BTreeSet<VdirCollection>, VdirCollectionListError> {
    let Some(entries) = dir_entries(io, root).await? else {
        return Err(VdirCollectionListError::NotDir(root.clone()));
    };

    let mut paths = BTreeSet::new();

    for entry in entries {
        if entry.name.starts_with('.') || entry.kind != FsKind::Dir {
            continue;
        }

        let path = root.join(&entry.name);

        if entry.name.contains(char::REPLACEMENT_CHARACTER) && !is_dir(io, &path).await? {
            debug!("left out collection {path}: its name is not UTF-8");
            continue;
        }

        paths.insert(path);
    }

    let mut collections = BTreeSet::new();

    for path in paths {
        let display_name = meta_read(io, &path.join(DISPLAYNAME)).await?;
        let description = meta_read(io, &path.join(DESCRIPTION)).await?;
        let color = meta_read(io, &path.join(COLOR)).await?;

        collections.insert(VdirCollection {
            path,
            display_name,
            description,
            color,
        });
    }

    trace!("found {} collections", collections.len());
    Ok(collections)
}

/// Whether a directory is at `path`, symbolic links followed. Only an
/// interruption fails.
async fn is_dir<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<bool, VdirFsError> {
    match io.path_meta(path.as_str()).await {
        Err(FsError::Interrupted) => Err(at(path)(FsError::Interrupted)),
        meta => Ok(meta.is_ok_and(|meta| meta.kind == FsKind::Dir)),
    }
}

/// The trimmed value of the metadata file `path`, none when it holds
/// nothing but white space, is missing, or is no regular file.
///
/// The file is read at once: only a read failing for another reason than
/// a missing path asks whether a regular file is there, which then fails
/// the read naming it.
async fn meta_read<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<Option<String>, VdirFsError> {
    let bytes = match io.file_read(path.as_str()).await {
        Ok(bytes) => bytes,
        Err(FsError::NotFound) => return Ok(None),
        Err(FsError::Interrupted) => return Err(at(path)(FsError::Interrupted)),
        Err(err) => {
            return match is_file(io, path).await? {
                true => Err(at(path)(err)),
                false => Ok(None),
            };
        }
    };

    let value = String::from_utf8_lossy(&bytes).trim().to_string();
    Ok(Some(value).filter(|value| !value.is_empty()))
}
