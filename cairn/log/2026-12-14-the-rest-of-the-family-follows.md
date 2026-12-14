---
cairn: log
change: the-rest-of-the-family-follows
landed: 2026-12-14
---

# The rest of the family follows

io-vdir follows io-free's change the-core-knows-no-request (rulings of 2026-12-13), under its follow-up the-rest-of-the-family-follows: io-free keeps the coroutine machinery and defines no request, the filesystem requests moving to io-fs, the random request to io-random, and the std hosts from io-free-hosts to io-fs-std and io-random-std. Nothing io-vdir does changes; the paths it names moved.

- `FsError`, `Fs`, `FsYield`, `FsIo`, `FsMeta`, `FsKind` and the `dir`, `file` and `path` requests come from `io_fs` instead of `io_free::fs`, and `RandomBytes`, `RandomIo` and `RandomError` from `io_random` instead of `io_free::random`; the coroutines ask them through the extension traits `io_fs::FsAsk` and `io_random::RandomAsk`, whose `random_bytes` checks the length given as io-free's did. The crate depends on io-fs and io-random beside io-free, pinned by git in `[patch.crates-io]` as io-free is.
- Tests: the scripted `fs` and `random` modules and tests/integration.rs's `FsUnsynced` name their slots `io_fs::FsSlot` and `io_random::RandomSlot` in place of `io_free::slot::Fs` and `io_free::slot::Random`; tests/integration.rs and the example run on io-fs-std and io-random-std (`fs: io_fs_std;`, `random: io_random_std;`, `io_fs_std::FsHostStd`), the dev-dependencies replacing io-free-hosts and its `std`, `fs` and `random` features.
- Docs: the README, the src/lib.rs, coroutine and client headers, the fourteen doc examples, CONTRIBUTING, AGENTS, docs/architecture.md and the spec name io-fs, io-random, io-fs-std and io-random-std where they named io-free's filesystem and random requests and io-free-hosts.

Tests: unchanged, 121 passed and 1 ignored doctest with the defaults, with all features and with `client` alone (unit 2, tests/client.rs 3, collection 25, integration 16, item 54, path 8, doctests 13), 102 with none and with `serde` alone; clippy clean with `-D warnings` on each; rustdoc clean with `-D warnings`; cargo deny passes.

Capabilities moved: client, testing, writes (paths and dependencies only).
