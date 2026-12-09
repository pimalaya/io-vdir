//! # Store an item
//!
//! Stores an item in a Vdir collection, blocking, on a catalogue over
//! io-free-hosts' std filesystem and random modules.
//!
//! Run with:
//!
//! ```sh
//! cargo run --example std_store_item
//! ```

use io_vdir::{
    client::VdirRun,
    collection::VdirCollection,
    item::{VdirItemKind, store::VdirItemStoreMode},
    path::VdirPath,
};
use tempfile::tempdir;

io_free::app! {
    fs: io_free_hosts::fs::std;
    random: io_free_hosts::random;
}

fn main() {
    let _ = env_logger::try_init();

    let tmp = tempdir().unwrap();
    let root = VdirPath::new(tmp.path().to_string_lossy().into_owned());

    let mut app = App::new(&());

    let collection_path = root.join("contacts");
    let collection = VdirCollection {
        path: collection_path.clone(),
        display_name: Some("Contacts".into()),
        description: None,
        color: Some("#3366ff".into()),
    };

    app.vdir_collection_create(&collection).unwrap();

    let contents = b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Alice\r\nEND:VCARD\r\n".to_vec();
    let kind = VdirItemKind::Vcard;
    let mode = VdirItemStoreMode::Replace;

    let out = app
        .vdir_item_store(&collection_path, None, kind, contents, mode)
        .unwrap();

    println!("Stored item:");
    println!("  ID:   {}", out.id);
    println!("  Path: {}", out.path);
}
