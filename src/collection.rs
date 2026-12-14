//! # Vdir collections
//!
//! Vdir collections: the [`VdirCollection`] handle plus the I/O-free
//! coroutines managing collection directories and their metadata
//! files (create, delete, list, rename, update).
//!
//! A collection is a directory holding items; it may also carry the
//! optional metadata markers (display name, description, color)
//! defined by the [vdir specification]. The coroutine submodules own
//! one operation each; this module owns the shared handle, the marker
//! file names they read and write, and how a create or an update writes
//! them.
//!
//! [vdir specification]: https://vdirsyncer.pimutils.org/en/stable/vdir.html#metadata

use core::hash::{Hash, Hasher};

use alloc::{string::String, vec::Vec};

use io_free::io::Io;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    coroutine::{
        VdirFsError, VdirIo, dir_sync, tmp_create, tmp_discard, tmp_rename, tmp_sync, tmp_write,
    },
    item::{TMP, TMP_LEN, VdirRandom, push_hex},
    path::VdirPath,
};

pub mod create;
pub mod delete;
pub mod list;
pub mod rename;
pub mod update;

/// File name of the optional UTF-8 display name marker.
pub(crate) const DISPLAYNAME: &str = "displayname";

/// File name of the optional UTF-8 description marker.
pub(crate) const DESCRIPTION: &str = "description";

/// File name of the optional `#RRGGBB` color marker.
pub(crate) const COLOR: &str = "color";

/// A Vdir collection.
///
/// Represents a directory that contains only items (vCard or
/// iCalendar files). A collection may also carry the optional
/// [metadata] files defined by the vdir specification.
///
/// See [`crate::item::VdirItem`].
///
/// [metadata]: https://vdirsyncer.pimutils.org/en/stable/vdir.html#metadata
#[derive(Clone, Debug, Default, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VdirCollection {
    /// On-disk directory of the collection.
    pub path: VdirPath,
    /// Display name of the collection, when the `displayname` file
    /// exists and is non-empty.
    pub display_name: Option<String>,
    /// Description of the collection, when the `description` file
    /// exists and is non-empty.
    pub description: Option<String>,
    /// ASCII `#RRGGBB` hex color of the collection, when the `color`
    /// file exists and is non-empty.
    pub color: Option<String>,
}

impl VdirCollection {
    /// Wraps `path` as a bare collection with no metadata. Performs
    /// no filesystem check.
    pub fn from_path(path: impl Into<VdirPath>) -> Self {
        Self {
            path: path.into(),
            display_name: None,
            description: None,
            color: None,
        }
    }

    /// Returns the collection id: the final path component, or an
    /// empty string when the path has no file name.
    pub fn id(&self) -> &str {
        self.path.file_name().unwrap_or("")
    }
}

impl Hash for VdirCollection {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.path.hash(state);
    }
}

impl AsRef<VdirPath> for VdirCollection {
    fn as_ref(&self) -> &VdirPath {
        &self.path
    }
}

impl From<VdirPath> for VdirCollection {
    fn from(path: VdirPath) -> Self {
        Self::from_path(path)
    }
}

/// The temporary file the metadata file `name` of `dir` is written to
/// before its rename, `<name>.<random>.tmp`, named after `seed`.
pub(crate) fn meta_tmp_path(dir: &VdirPath, name: &str, seed: [u8; TMP_LEN]) -> VdirPath {
    let mut tmp_name = format!("{name}.");
    push_hex(&mut tmp_name, &seed);
    tmp_name.push('.');
    tmp_name.push_str(TMP);
    dir.join(&tmp_name)
}

/// Writes each `(name, value)` of `fields` as the metadata file `name`
/// of `dir`, through a temporary file named after `random`, then renames
/// them all into place and flushes `dir`, once, when it wrote any.
///
/// Each temporary file is created empty, only when none is there (a
/// missing `dir` and its parents created then, once), its value written
/// into it and flushed, as [`vdir_item_store`] stages an item: no other
/// writer's file, nor what a symbolic link there points to, is ever
/// written. A failure but an interruption removes every temporary file
/// written and not renamed yet before failing. The flush of `dir`
/// failing fails naming it, every file in place.
///
/// [`vdir_item_store`]: crate::item::store::vdir_item_store
pub(crate) async fn meta_publish<V: VdirIo>(
    io: Io<V>,
    dir: &VdirPath,
    fields: &[(&str, &str)],
    random: &VdirRandom,
) -> Result<(), VdirFsError> {
    let mut staged = Vec::new();

    for &(name, value) in fields {
        let tmp_path = meta_tmp_path(dir, name, random.tmp);

        let written = match tmp_create(io, Some(dir), &tmp_path).await {
            Ok(()) => tmp_write(io, &tmp_path, value.as_bytes().to_vec()).await,
            Err(err) => Err(err),
        };

        let flushed = match written {
            Ok(()) => tmp_sync(io, &tmp_path).await,
            Err(err) => Err(err),
        };

        if let Err(err) = flushed {
            return meta_abort(io, &staged, err).await;
        }

        staged.push((tmp_path, dir.join(name)));
    }

    for (i, (tmp_path, final_path)) in staged.iter().enumerate() {
        if let Err(err) = tmp_rename(io, tmp_path, final_path).await {
            return meta_abort(io, &staged[i + 1..], err).await;
        }
    }

    if staged.is_empty() {
        return Ok(());
    }

    dir_sync(io, dir).await
}

/// Fails with `err`, removing the temporary files of `staged` first
/// unless `err` is an interruption.
async fn meta_abort<V: VdirIo>(
    io: Io<V>,
    staged: &[(VdirPath, VdirPath)],
    err: VdirFsError,
) -> Result<(), VdirFsError> {
    if !err.is_interrupted() {
        for (tmp_path, _) in staged {
            tmp_discard(io, tmp_path).await?;
        }
    }

    Err(err)
}
