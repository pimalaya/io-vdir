---
cairn: delta
change: the-app-catalogue
---

The full text of each requirement is in the folded spec; this delta names what moved.

## ADDED Requirements

In client:

- "Commands extend the runners": `VdirRun` and `VdirRunAsync` from `run_traits!`, bound by `VdirClientIo` (`VdirIo + RandomIo`), one command per operation named after its coroutine, returning `VdirClientError`, the async twin `Send`; only the four writing operations draw a `VdirRandom`; no client building its own host.

In testing:

- "Commands run on test catalogues": scripted `fs` and `random` modules, io-free-hosts' `fs::std` and `random` in a temporary directory, io-free-hosts a dev-dependency only.

## MODIFIED Requirements

In client:

- "Randomness is given, not asked": `VdirRandom::draw` asks one `RandomBytes` request of the host instead of the system entropy source under `std`.
- "Each error says its own level": `VdirClientError::Random` has a `RandomError` as its source.

In writes:

- "A write reported done is flushed to stable storage": the application's filesystem module answers the flushes; skipping them is a module of its own, no longer `VdirClientStd::skip_sync`. Scenario "A bulk import with skip_sync" becomes "A bulk import on a module skipping the flushes".

In listing:

- The read requirements name `vdir_item_list_read`, `vdir_item_read` and their readable twins, coroutines and commands alike, instead of the `VdirClient` methods.

## REMOVED Requirements

In client:

- "The client traits carry every operation": `VdirClient`, `VdirClientAsync` and `VdirClientStd` are gone.
