//! # Paths
//!
//! The forward-slash `VdirPath` newtype: joining, splitting and
//! stripping segments.

extern crate alloc;

use alloc::vec::Vec;

use io_vdir::path::VdirPath;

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
