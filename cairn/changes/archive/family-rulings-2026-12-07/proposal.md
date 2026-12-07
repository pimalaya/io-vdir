---
cairn: change
id: family-rulings-2026-12-07
status: landed
created: 2026-12-07
---

# The family rulings of 2026-12-07

## Why

The owner ruled on io-smtp on 2026-12-07 and carried several rulings to the whole family (io-free cairn/changes/family-migration, section "Owner rulings, 2026-12-07 (io-smtp review)"), io-smtp being the reference. Three reach io-vdir: the test layout (1), the client split (3) and the layout guard (5). The options rename (2) does not apply: io-vdir has no connect options. memchr (4) does not apply: io-vdir has no hand-rolled byte search.

## What

1. Tests: src/coroutine/script.rs moves to tests/scripted/mod.rs, and every test going through the public API moves to tests/, one submodule per source module in three new topical binaries (tests/collection.rs, tests/item.rs, tests/client.rs) plus tests/path.rs. src/ keeps the two unit tests of the private `is_stem` and `is_name` (src/path.rs).
2. Client split, as io-smtp a148a84: src/client.rs keeps the traits macro, the two traits and `IO`; `VdirClientError` moves to src/client/error.rs and `VdirClientStd` to src/client/std.rs (`std` feature). No re-export. No client/connect.rs and no `connect` feature: a filesystem client opens no connection, so it has no runtime-free preparation to share with a future async client; such a client would add only its pump beside client/std.rs.
3. Layout guard: `.github/scripts/check-rust-layout.sh` exits 0. Every module opens with a `//! # Title` header (examples and tests included, the `# Example` sections demoted to `##`), and `VdirFsError` with its impls opens src/coroutine.rs.

Breaking: `client::VdirClientError` is now `client::error::VdirClientError`, `client::VdirClientStd` is now `client::std::VdirClientStd`.
