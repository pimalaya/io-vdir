---
cairn: log
change: contacts-and-calendars-on-io-pim
landed: 2026-12-21
---

# The kind read by parsing

The binding told events from to-dos off the lines of a file, where Calendula 1.0.0 parsed it. A to-do that does not parse was left out in silence, where it was an `event-unreadable` entry, and one behind a byte order mark, a leading space, a folded `BEGIN` or one with parameters, or in a file of two calendars, was taken for a possible event and held a place in the page.

- The calendar half moved to src/pim/calendar.rs, behind the `ical` feature (ical-rs, implying `pim`): refused and undeclared without it, as in io-gcal, io-jmap and io-msgraph. A build for contacts holds no parser.
- `event_list` parses each item, keeps the kind asked and what the parser refuses.
- Tests: `a_to_do_is_told_from_an_event_however_it_is_written`, which failed on the line scan; tests/pim.rs needs `ical`.
- Spec: pim.md, testing.md.
