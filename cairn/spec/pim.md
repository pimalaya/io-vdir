---
cairn: spec
capability: pim
status: current
---

# io-pim binding

A vdir as a backend of io-pim's contact capabilities, behind the `pim` feature, and of its calendar ones, behind the `ical` feature.

### Requirement: The binding serves both domains
With the `pim` feature, off by default and implying `client`, `pim::VdirPimConfig` (the root) SHALL implement io-pim's `PimBackend`, `PimSessionOpen`, `PimCapabilities` and the contact capabilities, in their `Send` variant, `no_std`, with no parser. The calendar capabilities SHALL need the `ical` feature, off by default, implying `pim` and bringing ical-rs: without it, the ten of them keep the refusal of the contract and are left out of the declaration. Its session, `VdirPimSession`, SHALL hold the root alone: opening and closing it asks nothing, and each call reads the disk anew. `card_search` and `event_search` SHALL keep the refusal of the contract, the caller matching the items it lists: the first is left out of the declaration, the second declared not served.

#### Scenario: A build for contacts
- GIVEN a build with `pim` and without `ical`
- WHEN `calendar_list` runs
- THEN it is refused as unsupported, and ical-rs is not in the build

#### Scenario: A root that does not exist
- GIVEN a configuration whose root is missing
- WHEN `addressbook_list` runs
- THEN the session opens and no collection is listed

### Requirement: The capability called decides the domain
A vdir says nothing of what a collection holds, so every collection SHALL be listed as an address book and as a calendar. The domain of the capability called SHALL decide the rest: a contact one lists, adds, reads, updates and deletes `.vcf` files alone, an id naming an `.ics` file being not found, ``The item `<id>` is no vCard`` as its source; a calendar one lists and adds `.ics` files alone. `event_get`, `event_update` and `event_delete` SHALL take the file of the id whatever its extension, a `.vcf` one before an `.ics` one as the lookup finds them, an update keeping it: the caller reads the item and tells before it writes. Deleting a collection SHALL remove everything inside, the items of the other domain included.

#### Scenario: A calendar resource under the id of a card
- GIVEN a collection holding `x.ics` and no `x.vcf`
- WHEN `card_delete` runs with the id `x`
- THEN it fails coded `card-not-found` and the file stays

### Requirement: A collection is one directory name
A collection id SHALL be one directory name (`path::is_dir_name`: neither empty, `.` nor `..`, and holding no separator, a trailing one included), refused before any request otherwise, and name a directory of the root, symbolic links followed. Any other SHALL be ``Addressbook `<id>` not found`` coded `addressbook-not-found`, or ``Calendar `<id>` not found`` coded `calendar-not-found`, nothing read nor written: a store would create the directory, a listing read it as empty and a deletion remove whatever the path reaches. Only an interruption of that stat SHALL fail otherwise.

A creation SHALL name the directory by the id given, else by the name. One that is not one directory name SHALL be refused, uncoded (`backend`), before any request, ``Addressbook id `<id>` is not one directory name`` (`name` for a name, `Calendar` for a calendar), and an address book SHALL need a name, `Addressbook name cannot be empty`, where a calendar given an id needs none. A directory there already SHALL be ``Cannot create address book `<id>`: it exists already`` coded `addressbook-duplicate`, or `calendar` coded `calendar-duplicate`, its metadata files left as they are.

#### Scenario: A climbing id
- GIVEN the id `../keep`
- WHEN any capability naming a collection runs with it
- THEN it fails and no request is asked

### Requirement: Collections and their metadata
A listing SHALL give the collections by directory name, that name standing for a missing display name, none the default one. An update SHALL read the metadata files first, so that a field the params leave out keeps its value, and remove the file of a field cleared.

#### Scenario: A description cleared
- GIVEN a collection with a description and a colour
- WHEN `calendar_update` runs with the description `Some(None)`
- THEN the `description` file is gone and the colour stays

### Requirement: Listings read the whole collection
`card_list` and `event_list` SHALL read every file of the collection, in the order of their paths, and cut the page over the items of the domain read, `more` saying whether others follow. `event_list` SHALL parse each item with ical-rs and keep those holding a component of the kind asked before the page is cut, contents the parser refuses being kept for the caller to name. The kind SHALL never be read off the lines: a byte order mark, a leading space, a folded `BEGIN`, one with parameters or a second `VCALENDAR` hide no kind. A file that cannot be read SHALL hold no place: its error, naming its id, SHALL come with the first page alone, `Cannot read the card file` coded `card-unreadable` or `Cannot read item file <path>` coded `event-unreadable`. A file gone since the listing SHALL be left out with no error.

#### Scenario: A to-do that does not parse
- GIVEN a to-do with a line holding no colon
- WHEN `event_list` runs for events
- THEN it lists the to-do, which the caller fails to parse and names

#### Scenario: To-dos between events
- GIVEN a calendar holding a to-do, an event, a to-do and an event
- WHEN `event_list` runs for events with a `take` of one
- THEN it lists the first event, and `more` is true

### Requirement: A window is every item of the kind
The binding SHALL expand no series and compare no date nor `UID`: a window or a `UID` SHALL answer every item of the kind asked, and the error of every file unread, whatever its dates, `more` false. The caller expands the series and filters.

#### Scenario: A window holding nothing
- GIVEN a calendar of two events, none in the window
- WHEN `event_list` runs with that window
- THEN it lists both

### Requirement: Items carry no version
An item SHALL have no etag, and an add or an update answer none. A write naming a version SHALL be refused before any request, uncoded (`backend`), `The vdir backend has no ETag, so it cannot honour If-Match`, never done ungated. An add SHALL name the file by a random UUID, the name a calendar one asks not read, nor whom to mail. An update SHALL locate the item first and create none.

#### Scenario: An update of a missing item
- GIVEN an id no file has
- WHEN `card_update` runs with it
- THEN it fails coded `card-not-found` and no file is written

### Requirement: The failures of the binding
A failure SHALL read as the error of the coroutine as `VdirClientError` prints it, its text then its sources, coded `backend`, that error kept as its origin. Over it, an item the collection does not hold, or under an id none can have, SHALL be ``Card `<id>` not found in address book `<id>` `` coded `card-not-found`, or ``Event `<id>` not found in calendar `<id>` `` coded `event-not-found`. A file located and not read SHALL be ``Cannot read card `<id>` in address book `<id>` `` coded `card-unreadable`, or ``Read item `<id>` from calendar `<id>` `` coded `event-unreadable`.

#### Scenario: A file without the right to read it
- GIVEN an event whose file the host may not read
- WHEN `event_get` runs with its id
- THEN it fails coded `event-unreadable`, its sources naming the path then the refusal

### Requirement: What a caller needs beside the capabilities
A caller running the commands of `VdirRun` itself SHALL find what the binding uses: the root on the session, `VdirPimSession::collection_dir` giving the directory of a collection or none, `path::is_dir_name`, and `VdirPimDomain::error`, a `VdirClientError` worded as it is and coded for the domain.

#### Scenario: A command on an item that is not there
- GIVEN the `VdirClientError` of a `vdir_item_get` finding no file
- WHEN `VdirPimDomain::Calendar` words it
- THEN it is coded `event-not-found`, its text that of the library
