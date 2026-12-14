//! # The filesystem side of the coroutine core
//!
//! The core itself (vocabularies, driver, pump) lives in [io-free](io_free),
//! the filesystem requests in [io-fs](io_fs). Every coroutine of this crate
//! is an `async fn` bounded by [`VdirIo`], the requests of io-fs's
//! filesystem group it asks, one path per request, so it runs over any
//! vocabulary holding them: an application's catalogue holding a
//! filesystem module, or io-fs's own [`Fs`](io_fs::Fs) group for a host
//! answering the filesystem only.
//!
//! Vdir asks nothing outside the filesystem: the random bytes a store, a
//! copy or a collection create or update names its temporary files
//! after, and a store without an id its item, are given to the coroutine
//! before it runs, as a [`VdirRandom`](crate::item::VdirRandom).
//!
//! A failed request ends the coroutine with a [`VdirFsError`] naming the
//! path, unless the coroutine gives the failure a meaning of its own (a
//! missing collection listing nothing, a missing metadata file naming no
//! value, a file already gone removed). [`FsError::Interrupted`] always
//! ends it at once.

use core::{error::Error, fmt};

use alloc::vec::Vec;

use io_free::{io::Io, vocab::Yields};
use io_fs::{
    FsAsk, FsError,
    dir::{FsDirCreate, FsDirEntry, FsDirRead, FsDirRemove, FsDirSync},
    file::{
        FsFileCopy, FsFileRead, FsFileRemove, FsFileSync, FsFileWrite, FsFileWriteMode,
        FsFileWriteParams,
    },
    path::{FsKind, FsMeta, FsPathMeta, FsPathRename},
};
use log::warn;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::path::VdirPath;

/// A filesystem request failed on a path.
///
/// Its source is [`Self::err`], whose own source is the host's error when
/// it gave one.
#[derive(Clone, Debug)]
pub struct VdirFsError {
    /// The path the request named, its first one for a rename or a copy.
    pub path: VdirPath,
    /// Why the request failed.
    pub err: FsError,
}

impl VdirFsError {
    /// Builds the error of a request on `path`.
    pub fn new(path: impl Into<VdirPath>, err: FsError) -> Self {
        let path = path.into();
        Self { path, err }
    }

    /// Whether the host interrupted the request: the coroutine stopped at
    /// once and left its work where it was.
    pub fn is_interrupted(&self) -> bool {
        matches!(self.err, FsError::Interrupted)
    }
}

impl fmt::Display for VdirFsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vdir filesystem request on {} failed", self.path)
    }
}

impl Error for VdirFsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.err)
    }
}

/// What every Vdir coroutine asks: io-fs's filesystem requests but the
/// ranged reads and writes, the truncation and the canonicalization.
pub trait VdirIo:
    Yields<FsPathMeta>
    + Yields<FsPathRename>
    + Yields<FsDirRead>
    + Yields<FsDirCreate>
    + Yields<FsDirRemove>
    + Yields<FsDirSync>
    + Yields<FsFileRead>
    + Yields<FsFileWrite>
    + Yields<FsFileRemove>
    + Yields<FsFileCopy>
    + Yields<FsFileSync>
{
}

impl<V> VdirIo for V where
    V: Yields<FsPathMeta>
        + Yields<FsPathRename>
        + Yields<FsDirRead>
        + Yields<FsDirCreate>
        + Yields<FsDirRemove>
        + Yields<FsDirSync>
        + Yields<FsFileRead>
        + Yields<FsFileWrite>
        + Yields<FsFileRemove>
        + Yields<FsFileCopy>
        + Yields<FsFileSync>
{
}

/// What a stat tells about a file: enough to tell an unchanged file
/// from a rewritten one.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VdirFileMeta {
    /// Size in bytes.
    pub size: u64,
    /// Modification time, whole seconds since the Unix epoch.
    pub mtime_secs: i64,
    /// Modification time, sub-second remainder in nanoseconds.
    pub mtime_nanos: u32,
    /// Inode number, 0 where the platform has none.
    pub inode: u64,
}

impl From<FsMeta> for VdirFileMeta {
    /// The stat of `meta`, a modification time the platform does not
    /// give (or one before the epoch) read as the epoch.
    fn from(meta: FsMeta) -> Self {
        let (mtime_secs, mtime_nanos) = match meta.modified {
            Some(mtime) => (mtime.as_secs() as i64, mtime.subsec_nanos()),
            None => (0, 0),
        };

        Self {
            size: meta.len,
            mtime_secs,
            mtime_nanos,
            inode: meta.inode,
        }
    }
}

/// The error of a request on `path`, for `map_err`.
pub(crate) fn at(path: &VdirPath) -> impl FnOnce(FsError) -> VdirFsError + '_ {
    move |err| VdirFsError::new(path.clone(), err)
}

/// Whether `path` is a regular file, symbolic links followed.
///
/// Any failure but an interruption reads as no: a path that cannot be
/// reached is no item to work on.
pub(crate) async fn is_file<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<bool, VdirFsError> {
    Ok(file_meta(io, path).await?.is_some())
}

/// The stat of `path` when it is a regular file, symbolic links
/// followed; none when it is anything else, or cannot be reached.
///
/// Only an interruption fails.
pub(crate) async fn file_meta<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
) -> Result<Option<VdirFileMeta>, VdirFsError> {
    match io.path_meta(path.as_str()).await {
        Ok(meta) if meta.kind == FsKind::File => Ok(Some(meta.into())),
        Ok(_) => Ok(None),
        Err(FsError::Interrupted) => Err(at(path)(FsError::Interrupted)),
        Err(_) => Ok(None),
    }
}

/// The entries of the directory `path`: none when nothing is there, and
/// `None` when something else than a directory is.
///
/// A directory read fails with [`FsError::NotFound`] whether the path is
/// missing or names a file, so only then is the path stat'd, symbolic
/// links followed, to tell the two apart. A directory created between
/// the read and the stat lists nothing.
pub(crate) async fn dir_entries<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
) -> Result<Option<Vec<FsDirEntry>>, VdirFsError> {
    match io.dir_read(path.as_str()).await {
        Ok(entries) => return Ok(Some(entries)),
        Err(FsError::NotFound) => (),
        Err(err) => return Err(at(path)(err)),
    }

    match io.path_meta(path.as_str()).await {
        Ok(meta) if meta.kind == FsKind::Dir || meta.kind == FsKind::Missing => {
            Ok(Some(Vec::new()))
        }
        Ok(_) => Ok(None),
        Err(FsError::NotFound) => Ok(Some(Vec::new())),
        Err(err) => Err(at(path)(err)),
    }
}

/// Creates the empty file `path`, refusing to replace a file there
/// ([`FsError::AlreadyExists`]): the check and the creation are one
/// step, so the name is this operation's alone.
///
/// With `dir`, a directory missing (a store into a collection not
/// created yet) fails the creation with [`FsError::NotFound`]: `dir` and
/// its missing parents are then created and the creation asked once
/// more. The request carries no byte, so asking it again costs no copy
/// of an item.
pub(crate) async fn tmp_create<V: VdirIo>(
    io: Io<V>,
    dir: Option<&VdirPath>,
    path: &VdirPath,
) -> Result<(), VdirFsError> {
    let params = || FsFileWriteParams {
        path: path.as_str().into(),
        bytes: Vec::new(),
        mode: FsFileWriteMode::CreateNew,
        private: false,
    };

    let dir = match (io.file_write(params()).await, dir) {
        (Err(FsError::NotFound), Some(dir)) => dir,
        (reply, _) => return reply.map_err(at(path)),
    };

    io.dir_create(dir.as_str()).await.map_err(at(dir))?;
    io.file_write(params()).await.map_err(at(path))
}

/// Writes `bytes` as the whole file `path`, which [`tmp_create`]
/// created: the bytes are handed to the host as they are, never copied.
///
/// A write failing but for an interruption removes the file, as
/// [`tmp_discard`] does, before failing naming it.
pub(crate) async fn tmp_write<V: VdirIo>(
    io: Io<V>,
    path: &VdirPath,
    bytes: Vec<u8>,
) -> Result<(), VdirFsError> {
    let params = FsFileWriteParams {
        path: path.as_str().into(),
        bytes,
        mode: FsFileWriteMode::Create,
        private: false,
    };

    let err = match io.file_write(params).await {
        Ok(()) => return Ok(()),
        Err(err) => at(path)(err),
    };

    if !err.is_interrupted() {
        tmp_discard(io, path).await?;
    }

    Err(err)
}

/// Flushes `path`, the temporary file this operation wrote, to stable
/// storage, so its bytes are there before a rename names them.
///
/// A flush failing but for an interruption removes the file, as
/// [`tmp_discard`] does, before failing naming it.
pub(crate) async fn tmp_sync<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<(), VdirFsError> {
    let err = match io.file_sync(path.as_str()).await {
        Ok(()) => return Ok(()),
        Err(err) => at(path)(err),
    };

    if !err.is_interrupted() {
        tmp_discard(io, path).await?;
    }

    Err(err)
}

/// Fails with [`FsError::AlreadyExists`] naming `path` when something is
/// there, symbolic links followed.
///
/// [`FsPathRename`] replaces a file at its target and the filesystem
/// group has no rename refusing to, so this probe is how a store keeps
/// an id it minted from replacing an item. It narrows the race with
/// another writer taking the name between the probe and the rename; it
/// does not close it.
pub(crate) async fn path_free<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<(), VdirFsError> {
    match io.path_meta(path.as_str()).await {
        Ok(meta) if meta.kind != FsKind::Missing => {
            Err(VdirFsError::new(path.clone(), FsError::AlreadyExists))
        }
        Ok(_) | Err(FsError::NotFound) => Ok(()),
        Err(err) => Err(at(path)(err)),
    }
}

/// Renames `tmp`, the temporary file this operation wrote, onto `path`,
/// replacing a file there.
///
/// A rename failing but for an interruption removes `tmp`, as
/// [`tmp_discard`] does, before failing naming it.
pub(crate) async fn tmp_rename<V: VdirIo>(
    io: Io<V>,
    tmp: &VdirPath,
    path: &VdirPath,
) -> Result<(), VdirFsError> {
    let err = match rename(io, tmp, path).await {
        Ok(()) => return Ok(()),
        Err(err) => err,
    };

    if !err.is_interrupted() {
        tmp_discard(io, tmp).await?;
    }

    Err(err)
}

/// Flushes the directory `path` to stable storage, so the file a
/// [`tmp_rename`] published in it is there after a power cut.
///
/// A flush failing fails naming the directory: the rename is done, so no
/// temporary file is left to remove.
pub(crate) async fn dir_sync<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<(), VdirFsError> {
    io.dir_sync(path.as_str()).await.map_err(at(path))
}

/// Removes `path`, the temporary file of a failed or refused write.
///
/// A removal failing leaves a stray temporary file, which is no item: it
/// is logged, and only an interruption fails.
pub(crate) async fn tmp_discard<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<(), VdirFsError> {
    match io.file_remove(path.as_str()).await {
        Ok(()) | Err(FsError::NotFound) => Ok(()),
        Err(FsError::Interrupted) => Err(at(path)(FsError::Interrupted)),
        Err(err) => {
            warn!("could not remove {path}: {err}");
            Ok(())
        }
    }
}

/// Removes the file `path`; a file already gone is removed.
pub(crate) async fn file_remove<V: VdirIo>(io: Io<V>, path: &VdirPath) -> Result<(), VdirFsError> {
    match io.file_remove(path.as_str()).await {
        Ok(()) | Err(FsError::NotFound) => Ok(()),
        Err(err) => Err(at(path)(err)),
    }
}

/// Renames `from` to `to`, replacing a file there.
pub(crate) async fn rename<V: VdirIo>(
    io: Io<V>,
    from: &VdirPath,
    to: &VdirPath,
) -> Result<(), VdirFsError> {
    let reply = io.path_rename(from.as_str(), to.as_str()).await;
    reply.map_err(at(from))
}
