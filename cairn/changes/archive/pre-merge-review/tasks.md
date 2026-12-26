---
cairn: tasks
change: pre-merge-review
---

- [x] Hand-written `Display` and `Error` for every error (coroutine.rs, client.rs, collection/*.rs, item/*.rs); thiserror removed from Cargo.toml
- [x] crate-009: `VdirFsError` and `VdirClientError::Random` no longer print their cause; forwarding variants forward message and source
- [x] `VdirClientError` variants renamed Target_Verb without the crate prefix; tests/integration.rs follows
- [x] Test added: `client::tests::an_error_chain_says_each_level_once` (on the code before it fails: the variant was `VdirItemRead`, and `VdirFsError` read `/root/a.vcf: Path not found`)
- [x] `rust-version = "1.92"` (owner ruling, 2026-12-06)
- [x] CHANGELOG folded: one entry for the variants, one for the hand-written errors, the MSRV entry at 1.92, openings in the past tense
- [x] Fold the delta into cairn/spec/client.md, log, archive
- [x] Re-lock io-free and pimalaya-stream to their pushed `coroutine-v2` heads
