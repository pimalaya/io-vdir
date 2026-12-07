---
cairn: tasks
change: family-rulings-2026-12-07
---

- [x] Baseline: 91 unit, 17 integration and 13 doc tests pass; 24 guard hits
- [x] Ruling 1: scripted host to tests/scripted/mod.rs, public-API tests to tests/collection.rs, tests/item.rs, tests/client.rs and tests/path.rs; private ones kept in src/path.rs
- [x] Ruling 3: src/client.rs split into client/error.rs and client/std.rs, doc examples, example, tests and docs/architecture.md on the new paths
- [x] Ruling 5: module headers, item order of src/coroutine.rs; guard exits 0
- [x] Gates: tests, clippy, feature checks, docs, cairn/verify.sh, guard, cargo fmt
- [x] Delta folded into cairn/spec/client.md and cairn/spec/testing.md, log written, CHANGELOG updated
