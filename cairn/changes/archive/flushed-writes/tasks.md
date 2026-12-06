---
cairn: tasks
change: flushed-writes
---

- [x] Teach the scripted host of src/coroutine/script.rs the two flush requests
- [x] Write the tests first and see them fail: the order of a store, a copy and a metadata write; a failed file flush removing the temporary files and returning the flush's error; a failed directory flush naming the directory; the std client acknowledging both requests without flushing when `skip_sync` is set
- [x] Add `Yields<FsFileSync>` and `Yields<FsDirSync>` to `VdirIo`
- [x] Flush the temporary file before the rename and the collection directory after it in the store, the copy and the metadata publish
- [x] Add `VdirClientStd::skip_sync`
- [x] Fold the delta into cairn/spec/writes.md and cairn/spec/client.md, write the log entry, add the CHANGELOG entries under `[Unreleased]`
- [x] Run `cargo fmt`, clippy and the tests
