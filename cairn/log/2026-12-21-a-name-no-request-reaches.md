---
cairn: log
change: coroutine-v2
landed: 2026-12-21
---

# A name no request reaches

A directory whose name is not UTF-8 was listed as a collection under its lossy name since the port onto io-free, the directory read giving the kind of each entry where 0.3.0 asked it by path. No request reaches that name, so an application walking every collection failed on it. The listing asks for a name holding U+FFFD again and leaves it out when no directory answers; one really named with that character is listed, as 0.3.0 listed it. Items never showed it, each being stat'd.

- Spec: listing.md, one requirement added.
- Test: `a_name_that_is_not_utf8_is_left_out_of_a_listing` (tests/integration.rs, Linux), which failed on the listing before.
