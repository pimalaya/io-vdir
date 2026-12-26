---
cairn: tasks
change: the-app-catalogue
---

# Tasks

- [x] Coroutines and tests on io-free master's paths by concern
- [x] src/client.rs: `VdirClientIo`, `VdirRun` and `VdirRunAsync` through `run_traits!`; src/client/std.rs deleted; `VdirClientError` without `Fs` and `Transport`, `Random` over `RandomError`
- [x] `VdirRandom::draw` as a coroutine over `RandomBytes`
- [x] Cargo.toml: `std`, getrandom and pimalaya-stream removed, io-free-hosts as a dev-dependency (`std`, `fs`, `random`) patched on its master branch
- [x] tests/scripted/mod.rs catalogue modules; tests/client.rs on blocking and async catalogues; tests/integration.rs on io-free-hosts
- [x] Example and doc examples on `app!`
- [x] Docs: src/lib.rs header, README, CHANGELOG, AGENTS.md, CONTRIBUTING.md, docs/architecture.md
- [x] Spec folded (client, writes, listing, testing), log written
- [x] Gate: fmt, clippy on all targets with warnings denied (all features, none, `client`, default), tests (all, none, default), doc with warnings denied, layout guard, cairn/verify.sh
