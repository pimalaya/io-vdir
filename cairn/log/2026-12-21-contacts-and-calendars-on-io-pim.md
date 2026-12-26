---
cairn: log
change: contacts-and-calendars-on-io-pim
landed: 2026-12-21
---

# Contacts and calendars on io-pim

The feature `pim` adds `pim::VdirPimConfig`, the contact and calendar capabilities of io-pim over a vdir, the searches left out, taken from the adapters of Cardamum and Calendula: same results, texts and codes. The capability called decides between `.vcf` and `.ics` files. One rule is stricter than Calendula's adapter, out of reach of its commands: an event update naming a version is refused. `path::is_dir_name` is new and public; nothing else of the library changed.

- Spec: pim.md added; testing.md, where the tests of the binding live.
- Suspected bug kept: an event verb takes a `.vcf` file standing under its id, so Calendula's `event delete` removes one whose contents do not parse (seen on 1.0.0).
- An unread event gives the cause below the path again, as Calendula 1.0.0 printed it, which its adapter had lost with the move to io-fs.
