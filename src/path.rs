//! # Vdir paths
//!
//! Forward-slash separated path used by Vdir coroutines.

use core::fmt;

use alloc::string::String;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Forward-slash separated path.
///
/// Always uses `/` regardless of host OS. `std::fs::*` accepts
/// `/`-paths on both Unix and Windows, so no boundary conversion is
/// needed in the client layer.
#[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(transparent))]
pub struct VdirPath(String);

impl VdirPath {
    /// Builds a new path from `s` without validation.
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }

    /// Returns the path as a `&str`.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the underlying [`String`].
    pub fn into_string(self) -> String {
        self.0
    }

    /// Returns `true` when the path is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns a new path with `segment` appended after a `/`
    /// separator.
    ///
    /// If `self` is empty the result is `segment` alone (no leading
    /// `/`). Trailing `/` in `self` is normalized.
    pub fn join(&self, segment: &str) -> Self {
        let mut out = self.clone();
        out.push(segment);
        out
    }

    /// Appends `segment` to this path in place, inserting a `/`
    /// separator unless `self` is empty or already ends with one.
    pub fn push(&mut self, segment: &str) {
        if !self.0.is_empty() && !self.0.ends_with('/') {
            self.0.push('/');
        }
        self.0.push_str(segment);
    }

    /// Returns the final path component, if any.
    pub fn file_name(&self) -> Option<&str> {
        match self.0.rsplit_once('/') {
            Some((_, name)) if !name.is_empty() => Some(name),
            None if !self.0.is_empty() => Some(&self.0),
            _ => None,
        }
    }

    /// Returns the path without its final component, if any.
    pub fn parent(&self) -> Option<&str> {
        self.0.rsplit_once('/').map(|(parent, _)| parent)
    }

    /// Replaces the final component of this path with `name`.
    ///
    /// If `self` has no parent, the result is `name` alone.
    pub fn with_file_name(&self, name: &str) -> Self {
        match self.parent() {
            Some(parent) => Self::new(parent).join(name),
            None => Self::new(name),
        }
    }

    /// If `self` is rooted at `prefix`, returns the relative remainder
    /// (without leading `/`).
    pub fn strip_prefix(&self, prefix: &Self) -> Option<&str> {
        let rest = self.0.strip_prefix(prefix.as_str())?;
        Some(rest.strip_prefix('/').unwrap_or(rest))
    }

    /// Returns `true` when this path begins with `prefix`.
    pub fn starts_with(&self, prefix: &Self) -> bool {
        self.0.starts_with(prefix.as_str())
    }

    /// Iterates over the non-empty components of this path.
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.0.split('/').filter(|c| !c.is_empty())
    }
}

impl fmt::Display for VdirPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl From<String> for VdirPath {
    fn from(s: String) -> Self {
        Self(s)
    }
}

impl From<&str> for VdirPath {
    fn from(s: &str) -> Self {
        Self(s.into())
    }
}

impl AsRef<str> for VdirPath {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// Returns `true` when `stem` can take an extension and stay one path
/// component: not empty, no NUL and no path separator.
pub(crate) fn is_stem(stem: &str) -> bool {
    if stem.is_empty() || stem.contains(['/', '\0']) {
        return false;
    }

    !(cfg!(windows) && stem.contains(['\\', ':']))
}

/// Returns `true` when `name` is one visible path component: a stem
/// with no leading dot.
pub(crate) fn is_name(name: &str) -> bool {
    is_stem(name) && !name.starts_with('.')
}

/// Returns `true` when `name` is one directory name: one path component
/// that is the whole of it, neither empty, `.` nor `..`, and holding no
/// path separator, a trailing one included.
///
/// Joined to the root of a store, any other name reaches out of it, the
/// root itself, or below one of its collections. A name starting with a
/// dot is one, though no listing shows its directory.
pub fn is_dir_name(name: &str) -> bool {
    if matches!(name, "" | "." | "..") || name.contains('/') {
        return false;
    }

    !(cfg!(windows) && name.contains(['\\', ':']))
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use crate::path::{VdirPath, is_dir_name, is_name, is_stem};

    #[test]
    fn join_inserts_separator() {
        let p = VdirPath::new("a");
        assert_eq!(p.join("b").as_str(), "a/b");
    }

    #[test]
    fn join_on_empty_skips_separator() {
        let p = VdirPath::default();
        assert_eq!(p.join("a").as_str(), "a");
    }

    #[test]
    fn join_normalises_trailing_separator() {
        let p = VdirPath::new("a/");
        assert_eq!(p.join("b").as_str(), "a/b");
    }

    #[test]
    fn file_name_returns_last_segment() {
        assert_eq!(VdirPath::new("a/b/c").file_name(), Some("c"));
        assert_eq!(VdirPath::new("c").file_name(), Some("c"));
        assert_eq!(VdirPath::default().file_name(), None);
        assert_eq!(VdirPath::new("a/").file_name(), None);
    }

    #[test]
    fn parent_returns_path_without_last_segment() {
        assert_eq!(VdirPath::new("a/b/c").parent(), Some("a/b"));
        assert_eq!(VdirPath::new("a").parent(), None);
    }

    #[test]
    fn with_file_name_replaces_last_segment() {
        let p = VdirPath::new("a/b/c");
        assert_eq!(p.with_file_name("d").as_str(), "a/b/d");

        let p = VdirPath::new("a");
        assert_eq!(p.with_file_name("z").as_str(), "z");
    }

    #[test]
    fn strip_prefix_removes_leading_separator() {
        let p = VdirPath::new("root/sub/leaf");
        let root = VdirPath::new("root");
        assert_eq!(p.strip_prefix(&root), Some("sub/leaf"));
    }

    #[test]
    fn components_skips_empties() {
        let p = VdirPath::new("/a//b/");
        let parts: Vec<&str> = p.components().collect();
        assert_eq!(parts, ["a", "b"]);
    }

    #[test]
    fn is_stem_refuses_only_what_leaves() {
        for stem in ["alice", "a.b", "a b", "displayname", ".alice", ".."] {
            assert!(is_stem(stem), "{stem:?}");
        }

        for stem in ["", "a/b", "/a", "a/", "../a", "a\0b"] {
            assert!(!is_stem(stem), "{stem:?}");
        }
    }

    #[test]
    fn is_name_refuses_what_leaves_or_hides() {
        for name in ["alice", "a.b", "a b"] {
            assert!(is_name(name), "{name:?}");
        }

        for name in ["", ".", "..", ".alice", "a/b", "/a", "a/", "a\0b"] {
            assert!(!is_name(name), "{name:?}");
        }
    }

    #[test]
    fn is_dir_name_refuses_what_leaves_the_root() {
        for name in ["work", "a.b", "a b", ".work", "...", "a\0b"] {
            assert!(is_dir_name(name), "{name:?}");
        }

        for name in ["", ".", "..", "work/", "/work", "a/b", "../work", "./work"] {
            assert!(!is_dir_name(name), "{name:?}");
        }
    }
}
