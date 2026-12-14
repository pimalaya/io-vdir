//! # Vdir items
//!
//! Vdir items: the [`VdirItem`] handle, its [`VdirItemKind`] and the
//! [`VdirItemEntry`] a listing names it by, the [`VdirRandom`] bytes a
//! write names its files after, plus the I/O-free coroutines for the item
//! lifecycle (store, get, list, read, locate, copy, move, delete).
//!
//! An item is a single vCard ([RFC 6350]) or iCalendar ([RFC 5545])
//! file, as laid out by the [vdir specification]. The coroutine
//! submodules own one operation each; this module owns the shared
//! handle and the file extensions they key off.
//!
//! [RFC 6350]: https://www.rfc-editor.org/rfc/rfc6350
//! [RFC 5545]: https://www.rfc-editor.org/rfc/rfc5545
//! [vdir specification]: https://vdirsyncer.pimutils.org/en/stable/vdir.html

use core::hash::{Hash, Hasher};

use alloc::{string::String, vec::Vec};

use io_free::{io::Io, vocab::Yields};
use io_random::{RandomAsk, RandomBytes, RandomError};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::{
    coroutine::VdirFileMeta,
    path::{VdirPath, is_stem},
};

pub mod copy;
pub mod delete;
pub mod get;
pub mod list;
pub mod locate;
pub mod r#move;
pub mod read;
pub mod store;

/// File extension of vCard items.
pub(crate) const VCF: &str = "vcf";

/// File extension of iCalendar items.
pub(crate) const ICS: &str = "ics";

/// Temporary file extension used while atomically replacing an item
/// or a metadata file.
pub(crate) const TMP: &str = "tmp";

/// Number of random bytes a temporary file name is built from.
pub(crate) const TMP_LEN: usize = 8;

/// Number of random bytes a fresh UUIDv4 id is built from.
pub(crate) const UUID_LEN: usize = 16;

/// The random bytes an operation writing a file names its files after:
/// its temporary files, and the item itself when a store is given no id.
///
/// Randomness is given to the coroutine before it runs: the core asks for
/// none, so the same bytes give the same names. [`VdirRandom::draw`]
/// asks them of the host's secure source.
///
/// Each operation needs fresh bytes: reused, they name the files of an
/// earlier operation, and the operation fails, a store minting its id
/// finding the item minted first and a write finding a temporary file
/// still there. There is no default, which would be such a reuse.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct VdirRandom {
    /// The bytes of the temporary file names, written as lowercase
    /// hexadecimal digits.
    pub tmp: [u8; TMP_LEN],
    /// The bytes of a minted id, formatted as a UUIDv4; unused when the
    /// caller gives the id.
    pub id: [u8; UUID_LEN],
}

impl VdirRandom {
    /// Asks the host the bytes of the next names, from its secure source,
    /// in one [`RandomBytes`] request.
    pub async fn draw<V: Yields<RandomBytes>>(io: Io<V>) -> Result<Self, RandomError> {
        let bytes = io.random_bytes(TMP_LEN + UUID_LEN).await?;

        let mut tmp = [0; TMP_LEN];
        let mut id = [0; UUID_LEN];
        tmp.copy_from_slice(&bytes[..TMP_LEN]);
        id.copy_from_slice(&bytes[TMP_LEN..]);

        Ok(Self { tmp, id })
    }
}

/// Kind of a Vdir item.
///
/// Either an iCalendar component (`.ics`) or a vCard (`.vcf`).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum VdirItemKind {
    /// iCalendar variant: event, task, alarm, or any valid iCalendar
    /// component.
    Ical,
    /// vCard variant: a contact.
    Vcard,
}

impl VdirItemKind {
    /// Returns the file extension associated with the item kind.
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Ical => ICS,
            Self::Vcard => VCF,
        }
    }

    /// Parses an extension string into a [`VdirItemKind`].
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext {
            ICS => Some(Self::Ical),
            VCF => Some(Self::Vcard),
            _ => None,
        }
    }
}

/// A Vdir collection's item.
///
/// Carries the on-disk path, the parsed kind (from the file
/// extension) and the raw file bytes. The bytes stay raw: io-vdir
/// never decodes them, leaving the choice of vCard or iCalendar
/// parser to the caller.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VdirItem {
    /// On-disk path of the item file.
    pub path: VdirPath,
    /// Kind of the item, derived from the file extension.
    pub kind: VdirItemKind,
    /// Raw file bytes.
    pub contents: Vec<u8>,
    /// Stat of the item file, taken before its bytes were read.
    pub meta: VdirFileMeta,
}

impl VdirItem {
    /// Returns the item id: the file stem (final path component
    /// without the extension), or the whole file name when no
    /// extension is present.
    pub fn id(&self) -> Option<&str> {
        let name = self.path.file_name()?;
        Some(match name.rsplit_once('.') {
            Some((stem, _)) if !stem.is_empty() => stem,
            _ => name,
        })
    }

    /// Returns the item bytes.
    pub fn contents(&self) -> &[u8] {
        &self.contents
    }
}

impl Hash for VdirItem {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.path.hash(state);
    }
}

impl AsRef<VdirPath> for VdirItem {
    fn as_ref(&self) -> &VdirPath {
        &self.path
    }
}

/// A Vdir item as a listing names it, without its bytes.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct VdirItemEntry {
    /// Id of the item: its file stem.
    pub id: String,
    /// Kind of the item, derived from the file extension.
    pub kind: VdirItemKind,
    /// On-disk path of the item file.
    pub path: VdirPath,
    /// Stat of the item file when it was listed.
    pub meta: VdirFileMeta,
}

/// Builds the `(tmp, final)` paths for item `id` of `kind` under
/// `collection`. Bytes land on the first, named after `seed`, and are
/// renamed onto the second, so the item is only ever enumerated
/// whole. The caller checks `id` with [`is_stem`] first.
pub(crate) fn build_paths(
    collection: &VdirPath,
    id: &str,
    kind: VdirItemKind,
    seed: [u8; TMP_LEN],
) -> (VdirPath, VdirPath) {
    debug_assert!(is_stem(id));

    let ext = kind.extension();
    let final_path = collection.join(&format!("{id}.{ext}"));

    let mut tmp_name = format!("{id}.{ext}.");
    push_hex(&mut tmp_name, &seed);
    tmp_name.push('.');
    tmp_name.push_str(TMP);

    (collection.join(&tmp_name), final_path)
}

/// Appends `bytes` to `out` as lowercase hexadecimal digits.
pub(crate) fn push_hex(out: &mut String, bytes: &[u8]) {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";

    for byte in bytes {
        out.push(DIGITS[usize::from(byte >> 4)] as char);
        out.push(DIGITS[usize::from(byte & 0x0f)] as char);
    }
}
