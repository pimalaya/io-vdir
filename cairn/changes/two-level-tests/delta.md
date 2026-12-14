---
cairn: delta
change: two-level-tests
---

## ADDED Requirements

### Requirement: No module stands in for a host (testing)

No test SHALL run a catalogue whose module is written for the tests. Until owner question Q1 is ruled, tests/client.rs keeps `only_an_operation_writing_a_file_of_its_own_draws_random_bytes` on the scripted `fs` and `random` modules.

## MODIFIED Requirements

### Requirement: Two levels of tests (testing)

Replaces "Tests through the public API live in tests/". Unit tests SHALL live in src/, in the `#[cfg(test)] mod tests` closing the file of the items they test, and touch no filesystem. Tests driving a public coroutine by hand SHALL live in tests/, in the binary of their area (tests/collection.rs, tests/item.rs), on the one hand driver of the crate (tests/scripted/mod.rs). Integration tests SHALL live in tests/integration.rs and run the commands on an `app!` catalogue over io-fs-std and io-random-std in a temporary directory. Production code SHALL hold no test code.

### Requirement: The hand driver (testing)

Replaces "The scripted host": same driver, named for what it is (a `Pump` resumed by the test, no host).

## REMOVED Requirements

### Requirement: Commands run on test catalogues (testing)

Replaced by "No module stands in for a host": no catalogue over a module written for the tests, but for the draw test of tests/client.rs, kept until owner question Q1 is ruled.

### Scenario: Commands as futures (client, requirement "Commands extend the runners")

Its test ran on the scripted modules; that an `app_async!` catalogue runs a `run_traits!` command is io-free's behaviour (io-free tests/run_traits.rs `a_library_command_runs_on_an_async_catalogue`).
