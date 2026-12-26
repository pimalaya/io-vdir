---
cairn: delta
change: pre-merge-review
---

## ADDED Requirements

### Requirement: Each error says its own level

Every error SHALL be written by hand, with no derive crate, and its message SHALL describe its own level only: an error it wraps SHALL be its `source` and never part of its message. `VdirFsError` SHALL read `Vdir filesystem request on <path> failed`, its `FsError` as its source. `VdirClientError::Random` SHALL read `Failed to gather randomness for new file names`, the drawing error as its source. A variant forwarding another error SHALL read as that error and give its source. The variants of `VdirClientError` SHALL be named after the operation they wrap, Target_Verb without the crate prefix (`CollectionCreate`, `ItemStore`).

#### Scenario: A read failing on a missing file

- GIVEN an item read whose request on `/root/a.vcf` the host fails with `NotFound`
- WHEN the client returns `ItemRead(VdirItemReadError::Fs(_))`
- THEN its message is `Vdir filesystem request on /root/a.vcf failed`, its source reads `Path not found`, and nothing below it

## MODIFIED Requirements

## REMOVED Requirements
