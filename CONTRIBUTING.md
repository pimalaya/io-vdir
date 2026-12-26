# Contributing guide

Thank you for investing your time in contributing to I/O Vdir.

Whether you are a human or an AI agent, read these in order before touching the code:

1. the [Pimalaya README](https://github.com/pimalaya) for what the project is and how its repositories stack;
2. the [Pimalaya CONTRIBUTING](https://github.com/pimalaya/.github/blob/master/CONTRIBUTING.md) guide, which chains to the shared architecture and guidelines;
3. the inline header documentation, starting with src/lib.rs: it is the architecture document of this crate;
4. the docs/ folder for the development history and living plans.

Everything below documents only what differs from the Pimalaya standards.

## Feature matrix

I/O Vdir ships no network or TLS layer, so the shared three-layer build model does not apply. It never parses item bytes either, leaving vCard and iCalendar decoding to the consumer. On top of the I/O-free coroutines it exposes three features: client (the `VdirRun` and `VdirRunAsync` commands, no_std), serde, and pim (the io-pim binding, no_std, implying client, off by default). The crate ships no host. The tests are on two levels (GUIDELINES tests-002): unit tests in src/, coroutine tests in tests/ driving each coroutine by hand on one shared driver (tests/scripted/mod.rs), and integration tests in tests/integration.rs running the commands on an `app!` catalogue over io-fs-std's filesystem and io-random-std's random modules in a temporary directory, the io-pim binding having both in tests/pim.rs; the example runs on the same modules, dev-dependencies. Check that the coroutine core stays free of the gated code:

```sh
cargo build --no-default-features                    # coroutines only, no std leak
cargo build --no-default-features --features client  # commands, no std leak
cargo build --no-default-features --features serde   # (de)serialization of the handles
cargo build --no-default-features --features pim     # io-pim binding, no std leak
cargo build                                          # client and serde (default)
```
