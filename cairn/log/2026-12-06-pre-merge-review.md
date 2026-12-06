---
cairn: log
change: pre-merge-review
landed: 2026-12-06
---

# Pre-merge review fixes

The coherence review of 2026-12-06, before `coroutine-v2` is merged and released as v1.0.0. Every error is written by hand (GUIDELINES crate-008), thiserror leaving Cargo.toml, and says its own level once (crate-009): `VdirFsError` reads `Vdir filesystem request on <path> failed` where it printed `<path>: <FsError>` while returning that `FsError` as its source, and `VdirClientError::Random` no longer prints the drawing error it now returns as its source. Forwarding variants keep reading as the error they wrap. `VdirClientError`'s variants drop the crate prefix (`VdirCollectionCreate` is `CollectionCreate`), as ruling 12 did for io-smtp's `Greeting`. `rust-version` is 1.92, the family's single MSRV (owner ruling of 2026-12-06).

Capabilities moved: client ("Each error says its own level" added).

Verified by its tasks: `client::tests::an_error_chain_says_each_level_once` asserts the chain one level per message (on the code before, `VdirFsError` read `/root/a.vcf: Path not found`). No other test asserted a message. Follow-ups outside this repository: calendula and cardamum rename the `VdirClientError` variants they match when they move to the io-free port.
