---
cairn: spec
capability: testing
status: current
---

# Testing

Where the tests live and the host they run the coroutines on.

### Requirement: Tests through the public API live in tests/

A test going through the public API SHALL live in tests/, grouped by topic into a few test binaries, one submodule per source module; src/ SHALL keep only the unit tests of private items. No item SHALL be made public for a test.

#### Scenario: A coroutine test

- GIVEN a test running a public coroutine on the scripted host
- WHEN the crate is laid out
- THEN the test lives in tests/, in the binary of its area (tests/collection.rs, tests/item.rs, tests/client.rs, tests/path.rs)

### Requirement: The scripted host

The scripted host of tests/scripted/mod.rs SHALL run a coroutine with no filesystem: `script` and `run` check each request against the next step of a script, compared whole, and answer it with the step's reply, every step left unasked failing the test; `host` answers each request with a function instead. Every run SHALL tell the requests asked, in order. `random` SHALL give the `VdirRandom` of every name minted in tests, `0xab` bytes for the temporary file and `0xcd` bytes for the id.

### Requirement: Commands run on test catalogues

The commands SHALL be tested on `app!` and `app_async!` catalogues, never on a client of the tests' own: tests/client.rs over the scripted modules of tests/scripted/mod.rs (`fs`, answering each request with a function and telling every request, `random`, giving the bytes of `random` and counting its draws), tests/integration.rs over io-free-hosts' `fs::std` and `random` modules in a temporary directory, never a real store. io-free-hosts SHALL be a dev-dependency only, with its `std`, `fs` and `random` features.

#### Scenario: A test of a command

- GIVEN a test calling `vdir_item_store` without an id
- WHEN it runs on the scripted catalogue
- THEN the random module answers one draw, and the item is named after the `0xcd` bytes
