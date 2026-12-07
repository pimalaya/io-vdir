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
