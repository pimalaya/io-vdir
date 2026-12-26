---
cairn: spec
capability: testing
status: current
---

# Testing

Where the tests live and what they run on (GUIDELINES tests-002).

### Requirement: Two levels of tests

Unit tests SHALL live in src/, in the `#[cfg(test)] mod tests` closing the file of the items they test, and touch no filesystem. Tests driving a public coroutine by hand SHALL live in tests/, in the binary of their area (tests/collection.rs, tests/item.rs), one submodule per source module, on the one hand driver of the crate (tests/scripted/mod.rs). Integration tests SHALL live in tests/integration.rs and run the commands through the public API on an `app!` catalogue over io-fs-std's filesystem and io-random-std's random modules in a temporary directory, never a real store. The io-pim binding SHALL have both in tests/pim.rs, which needs the `ical` feature: `hand` drives its capabilities on the hand driver, `disk` runs them through io-pim's run and an endpoint on such a catalogue, io-process-std's module beside, which an endpoint asks. io-fs-std, io-process-std and io-random-std SHALL be dev-dependencies only. No item SHALL be made public for a test, and production code SHALL hold no test code.

#### Scenario: A pure function

- GIVEN a test of `VdirPath::join` or of `VdirClientError`'s messages
- WHEN the crate is laid out
- THEN the test lives in the `mod tests` closing src/path.rs or src/client/error.rs

#### Scenario: A coroutine

- GIVEN a test of `vdir_item_store` failing its rename
- WHEN the crate is laid out
- THEN the test lives in tests/item.rs, module `store`, and drives the coroutine by hand

### Requirement: The hand driver

The hand driver of tests/scripted/mod.rs SHALL run a coroutine with no filesystem, resuming its `Pump` from the test: `script` and `run` check each request against the next step of a script, compared whole, and answer it with the step's reply, every step left unasked failing the test; `host` answers each request with a function instead. Every run SHALL tell the requests asked, in order. `random` SHALL give the `VdirRandom` of every name minted in tests, `0xab` bytes for the temporary file and `0xcd` bytes for the id.

### Requirement: No module stands in for a host

No test SHALL run a catalogue whose module is written for the tests (a scripted filesystem, a counting random module, a host skipping the flushes). Until owner question Q1 of the two-level-tests change is ruled, tests/client.rs keeps one such test, `only_an_operation_writing_a_file_of_its_own_draws_random_bytes`, on the scripted `fs` and `random` modules of tests/scripted/mod.rs: which commands draw is reachable no other way while the command bodies live inside `run_traits!`.

#### Scenario: A test of a command

- GIVEN a test calling `vdir_item_store` without an id
- WHEN it runs in tests/integration.rs
- THEN it runs on io-fs-std and io-random-std in a temporary directory, and the item is named after a UUID
