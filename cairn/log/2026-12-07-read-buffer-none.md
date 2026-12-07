---
cairn: log
change: read-buffer-none
landed: 2026-12-07
---

# The pumps over Fs hold no read buffer

A cleanup from the coroutine-v2 audit of 2026-12-06. io-free's `Fs` vocabulary has no read request, a file read giving its bytes owned, yet each pump over it was given a `ReadBuffer::new(1, 1)` no byte ever reached. io-free has `buffer::ReadBufferNone` for such a pump since 840cad1, which allocates nothing: `VdirClientStd::run` (src/client.rs), `host` in src/coroutine/script.rs, the scripted host of the tests, and the pump of `concurrent_metadata_updates_stage_on_distinct_files` (tests/integration.rs) now run over `ReadBufferNone::default()`. Cargo.lock takes io-free 840cad1 for the type.

Capabilities moved: none. No behaviour changed, so no test was added: `cargo test --all-features` passes as it did.
