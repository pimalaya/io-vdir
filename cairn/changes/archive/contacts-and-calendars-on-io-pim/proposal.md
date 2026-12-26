---
cairn: change
id: contacts-and-calendars-on-io-pim
status: landed
created: 2026-12-21
---

# Contacts and calendars on io-pim

## Why

Cardamum and Calendula move onto io-pim's endpoints (their cairn, changes/on-endpoints). Each holds an adapter over this library, twins but for their texts and a few rules.

## What

A feature `pim` and `pim::VdirPimConfig`, one binding for both domains, which does what the adapters of the two 1.0.0 applications do: the same results in the same order, the same texts and codes. The words naming a command or an option stay the application's.

## Decisions

- **The domain decides, not a setting.** A collection does not say what it holds, so the capability called picks the extension, the texts and the codes. No feature per domain: neither needs a dependency.
- **An event verb takes the file its id names, kept from Calendula.** A `.vcf` file found first is read, rewritten or removed, where the contact half refuses an `.ics` one. Calendula reads the item before it writes and refuses what holds no event, but lets contents that do not parse through. Suspected bug, not fixed here.
- **A version is refused by every write.** Calendula's adapter ignored it on an update, unreachable from its commands: ignoring a gate would lose a change.
- **A window answers the whole kind.** The binding holds no parser, so it expands no series.
