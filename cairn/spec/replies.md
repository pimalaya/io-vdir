---
cairn: spec
capability: replies
status: current
---

# Failed requests

What a coroutine does with a request its host failed.

### Requirement: A failed request is no empty answer

A coroutine SHALL tell a missing path (`FsError::NotFound`) from a path it cannot reach for another reason, and SHALL NOT take a failed read for empty bytes. A listing skips an entry whose stat fails, a batch read reports an entry whose read fails, a read by id fails naming the path.

#### Scenario: A metadata file that cannot be read

- GIVEN a collection whose `displayname` is a regular file the host may not read
- WHEN the collections are listed
- THEN the listing fails naming `displayname` and the permission error
