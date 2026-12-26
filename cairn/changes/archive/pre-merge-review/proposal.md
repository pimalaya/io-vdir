---
cairn: change
id: pre-merge-review
status: landed
created: 2026-12-06
---

# Pre-merge review fixes

## Why

The coherence review of 2026-12-06, run before `coroutine-v2` is squash-merged and released as v1.0.0, found io-vdir still deriving its errors with thiserror (GUIDELINES crate-008), `VdirFsError` printing the `FsError` it also returns as its source (crate-009, `{path}: {err}`), and `VdirClientError` repeating the crate prefix in its variants (`VdirCollectionCreate`), the drift ruling 12 named for io-smtp's `SmtpGreeting`. The owner also ruled one MSRV for the whole family, 1.92.

## What

- Every error is written by hand: its own `core::fmt::Display` and `core::error::Error`, the `From` impls `?` and `run` need. thiserror leaves Cargo.toml.
- Each message says its own level once. `VdirFsError` reads `Vdir filesystem request on <path> failed`, its `FsError` as source; `VdirClientError::Random` reads `Failed to gather randomness for new file names`, the drawing error as source. A variant forwarding another error reads as that error and forwards its source. Messages printing an id, a name or a path keep their wording.
- `VdirClientError`'s variants are named Target_Verb without the crate prefix: `CollectionCreate`, `CollectionDelete`, `CollectionList`, `CollectionRename`, `CollectionUpdate`, `ItemLocate`, `ItemGet`, `ItemList`, `ItemRead`, `ItemStore`, `ItemCopy`, `ItemMove`, `ItemDelete`. Breaking for a caller matching them.
- `rust-version` is 1.92.

Consumers: Himalaya does not depend on io-vdir. calendula and cardamum match `VdirItemLocate`, `VdirItemGet`, `VdirItemDelete`, `VdirItemCopy` and `VdirItemMove` (src/vdir/client.rs, calendula src/vdir/backend.rs) against crates.io 0.3.0; their move to the io-free port renames them to `ItemLocate` and the rest. unfog and journal match none.
