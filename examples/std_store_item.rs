//! # Store an item
//!
//! Stores an item in a Vdir collection, blocking, on a catalogue over
//! io-fs-std's filesystem module and io-random-std's random module.
//!
//! Run with:
//!
//! ```sh
//! cargo run --example std_store_item
//! ```

use env_logger::try_init;
use io_free::app;
use io_vdir::{
    client::VdirRun,
    collection::VdirCollection,
    item::{VdirItemKind, store::VdirItemStoreMode},
    path::VdirPath,
};
use tempfile::tempdir;

app! {
    fs: io_fs_std;
    random: io_random_std;
}

fn main() {
    let _ = try_init();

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
