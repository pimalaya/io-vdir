//! # io-pim binding
//!
//! The capabilities of [`VdirPimConfig`]: `hand` drives them by hand, for
//! what a disk cannot be made to do, and `disk` runs them as an
//! application does, through io-pim's run and an endpoint, on a catalogue
//! over io-fs-std, io-process-std and io-random-std, in a temporary
//! directory.

extern crate alloc;

mod scripted;

use io_pim::{
    calendar::{PimEventListParams, PimEventScope},
    collection::{PimItemGetParams, PimItemListParams, PimItems},
    error::PimError,
};

const CARD: &str = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Alice\r\nEND:VCARD\r\n";

/// A calendar resource holding one component named `name`.
fn ical(name: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:{name}\r\nEND:{name}\r\nEND:VCALENDAR\r\n")
}

/// What a failure prints: its code, its text, then its sources.
fn printed(err: &PimError) -> Vec<&str> {
    let head = [err.code.name(), err.text.as_str()];
    let sources = err.sources.iter().map(String::as_str);
    head.into_iter().chain(sources).collect()
}

/// The ids a page lists, comma-joined, and whether others follow.
fn page(items: &PimItems) -> (String, bool) {
    let ids: Vec<_> = items.items.iter().map(|item| item.id.as_str()).collect();
    (ids.join(","), items.more)
}

fn item<'a>(collection: &'a str, id: &'a str) -> PimItemGetParams<'a> {
    PimItemGetParams { collection, id }
}

fn cards(collection: &str, skip: usize, take: Option<usize>) -> PimItemListParams<'_> {
    PimItemListParams {
        collection,
        skip,
        take,
    }
}

/// Every item of `calendar`, whatever its kind.
fn events(calendar: &str) -> PimEventListParams<'_> {
    let (skip, take) = (0, None);
    PimEventListParams {
        calendar,
        kind: None,
        scope: PimEventScope::Page { skip, take },
    }
}

mod hand {
    use core::error::Error;

    use io_free::io::Io;
    use io_fs::{Fs, FsError, path::FsKind};
    use io_pim::{
        calendar::{
            PimCalendarDelete, PimEventDelete, PimEventDeleteParams, PimEventGet, PimEventList,
        },
        collection::{PimCollectionDeleteParams, PimItemDeleteParams},
        contact::{PimAddressbookDelete, PimCardDelete, PimCardGet, PimCardList},
    };
    use io_vdir::{
        client::error::VdirClientError,
        coroutine::VdirFsError,
        path::VdirPath,
        pim::{VdirPimConfig, VdirPimSession},
    };

    use crate::{
        CARD, cards, events, ical, item, page, printed,
        scripted::{Ask, Reply, Run, entries, host},
    };

    const IO: Io<Fs> = Io::new();

    fn vdir() -> (VdirPimConfig, VdirPimSession) {
        let root = VdirPath::from("root");
        (
            VdirPimConfig { root: root.clone() },
            VdirPimSession { root },
        )
    }

    /// Answers a collection `root/mixed` of a card and three calendar
    /// resources, `gone.vcf`, `held.vcf` and `held.ics` failing their read.
    fn mixed(ask: &Ask) -> Reply {
        let names = [
            "a.vcf", "e.ics", "gone.vcf", "held.ics", "held.vcf", "t.ics",
        ];
        match ask {
            Ask::Meta(path) if path == "root/mixed" => Reply::Kind(FsKind::Dir),
            Ask::Meta(_) => Reply::Kind(FsKind::File),
            Ask::DirRead(_) => entries(&names.map(|name| (name, FsKind::File))),
            Ask::FileRead(path) => match path.trim_start_matches("root/mixed/") {
                "a.vcf" => Reply::Bytes(CARD.into()),
                "e.ics" => Reply::Bytes(ical("VEVENT").into()),
                "t.ics" => Reply::Bytes(ical("VTODO").into()),
                "gone.vcf" => Reply::Fail(FsError::NotFound),
                _ => Reply::Fail(FsError::PermissionDenied),
            },
            ask => panic!("unexpected {ask:?}"),
        }
    }

    /// The directory-name rule comes before anything: an id climbing out
    /// of the root is refused with no request.
    #[test]
    fn an_id_that_is_no_directory_name_asks_nothing() {
        let (config, mut session) = vdir();
        let none = |ask: &Ask| panic!("unexpected {ask:?}");

        for id in ["", ".", "..", "../keep", "work/", "/work"] {
            let book = format!("Addressbook `{id}` not found");
            let calendar = format!("Calendar `{id}` not found");
            let delete = PimCollectionDeleteParams { id };
            let gone = PimItemDeleteParams {
                collection: id,
                id: "a",
                if_match: None,
            };
            let event = PimEventDeleteParams {
                item: gone,
                send_updates: None,
            };

            let errs = [
                host(config.addressbook_delete(IO, &mut session, &delete), none)
                    .output
                    .err(),
                host(
                    config.card_list(IO, &mut session, &cards(id, 0, None)),
                    none,
                )
                .output
                .err(),
                host(config.card_get(IO, &mut session, &item(id, "a")), none)
                    .output
                    .err(),
                host(config.card_delete(IO, &mut session, &gone), none)
                    .output
                    .err(),
            ];
            for err in errs {
                let err = err.unwrap();
                assert_eq!(printed(&err), ["addressbook-not-found", book.as_str()]);
            }

            let errs = [
                host(config.calendar_delete(IO, &mut session, &delete), none)
                    .output
                    .err(),
                host(config.event_list(IO, &mut session, &events(id)), none)
                    .output
                    .err(),
                host(config.event_get(IO, &mut session, &item(id, "a")), none)
                    .output
                    .err(),
                host(config.event_delete(IO, &mut session, &event), none)
                    .output
                    .err(),
            ];
            for err in errs {
                let err = err.unwrap();
                assert_eq!(printed(&err), ["calendar-not-found", calendar.as_str()]);
            }
        }
    }

    /// An interrupted stat ends the call, where any other failure of it is
    /// a collection that is not there.
    #[test]
    fn a_collection_that_cannot_be_reached_is_not_found_unless_interrupted() {
        let (config, mut session) = vdir();
        let mut list = |err: FsError| {
            let params = cards("work", 0, None);
            let coroutine = config.card_list(IO, &mut session, &params);
            let Run { output, asks } = host(coroutine, |_| Reply::Fail(err.clone()));
            assert_eq!(asks, [Ask::meta("root/work")]);
            output.unwrap_err()
        };

        let err = list(FsError::PermissionDenied);
        let text = "Addressbook `work` not found";
        assert_eq!(printed(&err), ["addressbook-not-found", text]);

        let err = list(FsError::Interrupted);
        let texts = [
            "backend",
            "Vdir filesystem request on root/work failed",
            "Filesystem request interrupted by the host",
        ];
        assert_eq!(printed(&err), texts);
        assert!(err.origin.unwrap().is::<VdirFsError>());
    }

    /// Each domain reads its own files of a directory mixing them and
    /// names its own unread ones; a file gone since the listing is no
    /// item.
    #[test]
    fn a_directory_mixing_kinds_is_read_by_domain() {
        let (config, mut session) = vdir();

        let params = cards("mixed", 0, None);
        let listed = host(config.card_list(IO, &mut session, &params), mixed);
        let listed = listed.output.unwrap();
        assert_eq!(page(&listed), ("a".into(), false));
        let (id, err) = &listed.errors[0];
        assert_eq!((listed.errors.len(), id.as_deref()), (1, Some("held")));
        let texts = [
            "card-unreadable",
            "Cannot read the card file",
            "Permission denied on path",
        ];
        assert_eq!(printed(err), texts);

        let listed = host(config.event_list(IO, &mut session, &events("mixed")), mixed);
        let listed = listed.output.unwrap();
        assert_eq!(page(&listed), ("e,t".into(), false));
        let (id, err) = &listed.errors[0];
        assert_eq!((listed.errors.len(), id.as_deref()), (1, Some("held")));
        let texts = [
            "event-unreadable",
            "Cannot read item file root/mixed/held.ics",
            "Permission denied on path",
        ];
        assert_eq!(printed(err), texts);
    }

    /// A read keeps the error the client gives, which a caller reads back.
    #[test]
    fn a_file_located_and_not_read_is_unreadable() {
        let (config, mut session) = vdir();

        let params = item("mixed", "held");
        let read = host(config.card_get(IO, &mut session, &params), mixed);
        let err = read.output.unwrap_err();
        let texts = [
            "card-unreadable",
            "Cannot read card `held` in address book `mixed`",
            "Vdir filesystem request on root/mixed/held.vcf failed",
            "Permission denied on path",
        ];
        assert_eq!(printed(&err), texts);
        let origin = err.origin.unwrap().downcast::<VdirClientError>().unwrap();
        assert!(matches!(*origin, VdirClientError::ItemGet(_)));
        assert!(origin.source().is_some());

        let only_ics = |ask: &Ask| match ask {
            Ask::Meta(path) if path.ends_with(".vcf") => Reply::Fail(FsError::NotFound),
            ask => mixed(ask),
        };
        let read = host(config.event_get(IO, &mut session, &params), only_ics);
        let texts = [
            "event-unreadable",
            "Read item `held` from calendar `mixed`",
            "Vdir filesystem request on root/mixed/held.ics failed",
            "Permission denied on path",
        ];
        assert_eq!(printed(&read.output.unwrap_err()), texts);
    }
}

mod disk {
    use std::{fs, path::Path};

    use chrono::{DateTime, Utc};
    use io_free::app;
    use io_pim::{
        backends::PimBackends,
        calendar::{
            PimComponentKind, PimEventAddParams, PimEventDeleteParams, PimEventListParams,
            PimEventScope, PimEventUpdateParams, PimEventWindow,
        },
        capability::{PimCapabilities, PimCapability, PimSupport},
        collection::{
            PimCollection, PimCollectionCreateParams, PimCollectionDeleteParams,
            PimCollectionListParams, PimCollectionUpdateParams, PimItemAddParams,
            PimItemDeleteParams, PimItemUpdateParams,
        },
        endpoint::PimEndpoint,
        run::PimRun,
    };
    use io_vdir::{path::VdirPath, pim::VdirPimConfig};
    use tempfile::{TempDir, tempdir};

    use crate::{CARD, cards, events, ical, item, page, printed};

    app! {
        fs: io_fs_std;
        process: io_process_std;
        random: io_random_std;
    }

    const NO_ETAG: [&str; 2] = [
        "backend",
        "The vdir backend has no ETag, so it cannot honour If-Match",
    ];

    /// An application holding one vdir, and its root.
    struct Disk {
        app: App<'static>,
        backends: PimBackends<PimEndpoint<VdirPimConfig>>,
        root: TempDir,
    }

    impl Disk {
        /// A root holding the directory `work`, with the files given.
        fn new(files: &[(&str, &str)]) -> Self {
            let root = tempdir().unwrap();
            fs::create_dir(root.path().join("work")).unwrap();
            for (name, contents) in files {
                fs::write(root.path().join("work").join(name), contents).unwrap();
            }

            let config = VdirPimConfig {
                root: VdirPath::new(root.path().to_str().unwrap()),
            };
            let mut backends = PimBackends::new();
            backends.push("vdir", PimEndpoint::new(config, None));
            let app = App::new(&());
            Self {
                app,
                backends,
                root,
            }
        }

        fn read(&self, path: &str) -> Option<String> {
            fs::read_to_string(self.root.path().join(path)).ok()
        }

        /// The names under `path`, sorted.
        fn names(&self, path: impl AsRef<Path>) -> Vec<String> {
            let dir = fs::read_dir(self.root.path().join(path)).unwrap();
            let names = dir.map(|entry| entry.unwrap().file_name().into_string().unwrap());
            let mut names: Vec<_> = names.collect();
            names.sort();
            names
        }

        fn listed(
            &mut self,
            kind: Option<PimComponentKind>,
            scope: PimEventScope<'_>,
        ) -> (String, bool) {
            let calendar = "work";
            let params = PimEventListParams {
                calendar,
                kind,
                scope,
            };
            page(&self.app.event_list(&mut self.backends, &params).unwrap())
        }
    }

    fn create<'a>(id: Option<&'a str>, name: &'a str) -> PimCollectionCreateParams<'a> {
        PimCollectionCreateParams {
            id,
            name,
            description: None,
            color: None,
        }
    }

    fn update<'a>(id: &'a str, contents: &'a str) -> PimItemUpdateParams<'a> {
        PimItemUpdateParams {
            collection: "work",
            id,
            contents: contents.as_bytes(),
            if_match: None,
            read: None,
        }
    }

    fn delete(id: &str) -> PimItemDeleteParams<'_> {
        PimItemDeleteParams {
            collection: "work",
            id,
            if_match: None,
        }
    }

    fn event_update<'a>(item: PimItemUpdateParams<'a>) -> PimEventUpdateParams<'a> {
        PimEventUpdateParams {
            item,
            send_updates: None,
        }
    }

    fn event_delete<'a>(item: PimItemDeleteParams<'a>) -> PimEventDeleteParams<'a> {
        PimEventDeleteParams {
            item,
            send_updates: None,
        }
    }

    /// The same directories are address books and calendars, by name, a
    /// hidden one left out; a cleared field loses its file.
    #[test]
    fn a_collection_lives_from_its_creation_to_its_deletion() {
        let Disk {
            app,
            backends,
            root,
        } = &mut Disk::new(&[]);
        fs::create_dir(root.path().join(".git")).unwrap();

        let params = PimCollectionCreateParams {
            id: Some("friends"),
            name: "Friends",
            description: Some("Close ones"),
            color: Some("#3366ff"),
        };
        let created = app.addressbook_create(backends, &params).unwrap();
        assert_eq!(created.id, "friends");
        let created = app
            .calendar_create(backends, &create(None, "Home"))
            .unwrap();
        assert_eq!(created.id, "Home");

        let list = PimCollectionListParams;
        let books = app.addressbook_list(backends, &list).unwrap().collections;
        let calendars = app.calendar_list(backends, &list).unwrap().collections;
        assert_eq!(books, calendars);
        let friends = PimCollection {
            id: "friends".into(),
            name: "Friends".into(),
            description: Some("Close ones".into()),
            color: Some("#3366ff".into()),
            default: false,
        };
        let bare = |id: &str| PimCollection {
            id: id.into(),
            name: id.into(),
            ..Default::default()
        };
        assert_eq!(books, [bare("Home"), friends.clone(), bare("work")]);

        let params = PimCollectionUpdateParams {
            id: "friends",
            name: None,
            description: Some(None),
            color: Some(Some("#000000")),
        };
        app.addressbook_update(backends, &params).unwrap();
        let params = PimCollectionUpdateParams {
            id: "friends",
            name: Some("Pals"),
            description: None,
            color: None,
        };
        app.calendar_update(backends, &params).unwrap();
        let books = app.addressbook_list(backends, &list).unwrap().collections;
        let pals = PimCollection {
            name: "Pals".into(),
            description: None,
            color: Some("#000000".into()),
            ..friends
        };
        assert_eq!(books[1], pals);
        assert!(!root.path().join("friends/description").exists());

        let params = PimCollectionDeleteParams { id: "friends" };
        app.addressbook_delete(backends, &params).unwrap();
        let params = PimCollectionDeleteParams { id: "Home" };
        app.calendar_delete(backends, &params).unwrap();
        let books = app.addressbook_list(backends, &list).unwrap().collections;
        assert_eq!(books, [bare("work")]);
    }

    /// Nothing is written of a collection refused, the one there kept as it
    /// is.
    #[test]
    fn a_creation_is_refused_on_a_name_taken_or_that_is_no_directory_name() {
        let mut disk = Disk::new(&[("displayname", "Work")]);
        let refusals = [
            (
                Some("work"),
                "Other",
                "addressbook-duplicate",
                "Cannot create address book `work`: it exists already",
            ),
            (
                None,
                "work",
                "addressbook-duplicate",
                "Cannot create address book `work`: it exists already",
            ),
            (None, "", "backend", "Addressbook name cannot be empty"),
            (Some("a"), "", "backend", "Addressbook name cannot be empty"),
            (
                None,
                "a/b",
                "backend",
                "Addressbook name `a/b` is not one directory name",
            ),
            (
                Some("../a"),
                "A",
                "backend",
                "Addressbook id `../a` is not one directory name",
            ),
        ];
        for (id, name, code, text) in refusals {
            let created = disk
                .app
                .addressbook_create(&mut disk.backends, &create(id, name));
            assert_eq!(printed(&created.unwrap_err()), [code, text]);
        }

        let refusals = [
            (
                Some("work"),
                "Other",
                "calendar-duplicate",
                "Cannot create calendar `work`: it exists already",
            ),
            (
                None,
                "",
                "backend",
                "Calendar name `` is not one directory name",
            ),
            (
                None,
                "a/b",
                "backend",
                "Calendar name `a/b` is not one directory name",
            ),
            (
                Some(".."),
                "A",
                "backend",
                "Calendar id `..` is not one directory name",
            ),
        ];
        for (id, name, code, text) in refusals {
            let created = disk
                .app
                .calendar_create(&mut disk.backends, &create(id, name));
            assert_eq!(printed(&created.unwrap_err()), [code, text]);
        }

        assert_eq!(disk.names("."), ["work"]);
        assert_eq!(disk.names("work"), ["displayname"]);
        assert_eq!(disk.read("work/displayname").unwrap(), "Work");
    }

    /// A calendar takes an empty name when it is given an id, an address
    /// book none.
    #[test]
    fn a_calendar_given_an_id_needs_no_name() {
        let mut disk = Disk::new(&[]);
        let params = create(Some("home"), "");
        let created = disk.app.calendar_create(&mut disk.backends, &params);
        assert_eq!(created.unwrap().id, "home");
        assert!(disk.names("home").is_empty());
    }

    #[test]
    fn a_collection_that_is_not_there_is_never_created_nor_listed_as_empty() {
        let Disk {
            app,
            backends,
            root,
        } = &mut Disk::new(&[]);
        fs::write(root.path().join("file"), "").unwrap();

        for id in ["nope", "file"] {
            let change = PimCollectionUpdateParams {
                id,
                name: Some("Nope"),
                description: None,
                color: None,
            };
            let contents = CARD.as_bytes();
            let add = PimItemAddParams {
                collection: id,
                contents,
            };

            let errs = [
                app.addressbook_update(backends, &change).err(),
                app.card_list(backends, &cards(id, 0, None)).err(),
                app.card_add(backends, &add).err(),
            ];
            let text = format!("Addressbook `{id}` not found");
            for err in errs {
                assert_eq!(printed(&err.unwrap()), ["addressbook-not-found", &text]);
            }

            let add = PimEventAddParams {
                item: add,
                name: None,
                send_updates: None,
            };
            let errs = [
                app.calendar_update(backends, &change).err(),
                app.event_list(backends, &events(id)).err(),
                app.event_add(backends, &add).err(),
            ];
            let text = format!("Calendar `{id}` not found");
            for err in errs {
                assert_eq!(printed(&err.unwrap()), ["calendar-not-found", &text]);
            }
        }

        assert!(!root.path().join("nope").exists());
    }

    #[test]
    fn a_card_lives_from_its_add_to_its_deletion() {
        let mut disk = Disk::new(&[]);
        let params = PimItemAddParams {
            collection: "work",
            contents: CARD.as_bytes(),
        };
        let added = disk.app.card_add(&mut disk.backends, &params).unwrap();
        let id = added.id.as_str();
        assert_eq!((id.len(), added.etag), (36, None));
        assert_eq!(disk.names("work"), [format!("{id}.vcf")]);

        let read = disk.app.card_get(&mut disk.backends, &item("work", id));
        let read = read.unwrap().item;
        assert_eq!((read.id.as_str(), read.collection.as_str()), (id, "work"));
        assert_eq!((read.etag, read.summary), (None, None));
        assert_eq!(read.contents.unwrap(), CARD.as_bytes());

        let changed = CARD.replace("Alice", "Alicia");
        let params = update(id, &changed);
        let updated = disk.app.card_update(&mut disk.backends, &params);
        assert_eq!(updated.unwrap().etag, None);
        assert_eq!(disk.read(&format!("work/{id}.vcf")).unwrap(), changed);

        disk.app
            .card_delete(&mut disk.backends, &delete(id))
            .unwrap();
        assert!(disk.names("work").is_empty());
    }

    /// A card verb never reads, rewrites nor removes an `.ics` file.
    #[test]
    fn a_card_that_is_not_there_is_not_found_and_never_created() {
        let mut disk = Disk::new(&[("event.ics", "kept")]);
        let missing = [
            ("nope", "Vdir item locate failed: item nope not found"),
            ("a/b", "Vdir item locate failed: invalid item id \"a/b\""),
            ("event", "The item `event` is no vCard"),
        ];

        for (id, source) in missing {
            let Disk { app, backends, .. } = &mut disk;
            let errs = [
                app.card_get(backends, &item("work", id)).err(),
                app.card_update(backends, &update(id, CARD)).err(),
                app.card_delete(backends, &delete(id)).err(),
            ];
            let text = format!("Card `{id}` not found in address book `work`");
            for err in errs {
                assert_eq!(printed(&err.unwrap()), ["card-not-found", &text, source]);
            }
        }

        assert_eq!(disk.names("work"), ["event.ics"]);
        assert_eq!(disk.read("work/event.ics").unwrap(), "kept");
    }

    /// An event verb takes the file its id names whatever its extension, a
    /// `.vcf` one first: the caller reads it and tells before it writes.
    #[test]
    fn an_event_verb_takes_the_file_its_id_names() {
        let event = ical("VEVENT");
        let mut disk = Disk::new(&[("both.vcf", CARD), ("both.ics", &event)]);

        let read = disk
            .app
            .event_get(&mut disk.backends, &item("work", "both"));
        assert_eq!(read.unwrap().item.contents.unwrap(), CARD.as_bytes());

        let params = event_update(update("both", "changed"));
        disk.app.event_update(&mut disk.backends, &params).unwrap();
        assert_eq!(disk.read("work/both.vcf").unwrap(), "changed");
        assert_eq!(disk.read("work/both.ics").unwrap(), event);

        let params = event_delete(delete("both"));
        disk.app.event_delete(&mut disk.backends, &params).unwrap();
        assert_eq!(disk.names("work"), ["both.ics"]);
    }

    /// The name asked for a resource is CalDAV's.
    #[test]
    fn an_event_lives_from_its_add_to_its_deletion() {
        let mut disk = Disk::new(&[]);
        let event = ical("VEVENT");
        let params = PimEventAddParams {
            item: PimItemAddParams {
                collection: "work",
                contents: event.as_bytes(),
            },
            name: Some("uid.ics"),
            send_updates: None,
        };
        let added = disk.app.event_add(&mut disk.backends, &params).unwrap();
        let id = added.id.as_str();
        assert_eq!(disk.names("work"), [format!("{id}.ics")]);

        let read = disk.app.event_get(&mut disk.backends, &item("work", id));
        let read = read.unwrap().item;
        assert_eq!((read.id.as_str(), read.etag), (id, None));
        assert_eq!(read.contents.unwrap(), event.as_bytes());

        let todo = ical("VTODO");
        let params = event_update(update(id, &todo));
        disk.app.event_update(&mut disk.backends, &params).unwrap();
        assert_eq!(disk.read(&format!("work/{id}.ics")).unwrap(), todo);

        let params = event_delete(delete(id));
        disk.app.event_delete(&mut disk.backends, &params).unwrap();
        assert!(disk.names("work").is_empty());
    }

    #[test]
    fn an_event_that_is_not_there_is_not_found_and_never_created() {
        let mut disk = Disk::new(&[]);
        let Disk { app, backends, .. } = &mut disk;
        let event = ical("VEVENT");
        let errs = [
            app.event_get(backends, &item("work", "nope")).err(),
            app.event_update(backends, &event_update(update("nope", &event)))
                .err(),
            app.event_delete(backends, &event_delete(delete("nope")))
                .err(),
        ];
        let texts = [
            "event-not-found",
            "Event `nope` not found in calendar `work`",
            "Vdir item locate failed: item nope not found",
        ];
        for err in errs {
            assert_eq!(printed(&err.unwrap()), texts);
        }
        assert!(disk.names("work").is_empty());
    }

    /// A write cannot be gated on a version no item has: it is refused and
    /// not done ungated.
    #[test]
    fn a_write_naming_a_version_is_refused() {
        let event = ical("VEVENT");
        let mut disk = Disk::new(&[("c.vcf", CARD), ("e.ics", &event)]);
        let Disk { app, backends, .. } = &mut disk;
        let if_match = Some("1");

        let changed = |id| PimItemUpdateParams {
            if_match,
            ..update(id, "changed")
        };
        let gone = |id| PimItemDeleteParams {
            if_match,
            ..delete(id)
        };
        let errs = [
            app.card_update(backends, &changed("c")).err(),
            app.card_delete(backends, &gone("c")).err(),
            app.event_update(backends, &event_update(changed("e")))
                .err(),
            app.event_delete(backends, &event_delete(gone("e"))).err(),
        ];
        for err in errs {
            assert_eq!(printed(&err.unwrap()), NO_ETAG);
        }

        assert_eq!(disk.read("work/c.vcf").unwrap(), CARD);
        assert_eq!(disk.read("work/e.ics").unwrap(), event);
    }

    #[test]
    fn cards_are_paged_by_file_name() {
        let files = ["c.vcf", "a.vcf", "b.ics", "d.vcf", "note.txt", "x.vcf.tmp"];
        let mut disk = Disk::new(&files.map(|name| (name, CARD)));
        let Disk { app, backends, .. } = &mut disk;
        let mut list = |skip, take| {
            let listed = app.card_list(backends, &cards("work", skip, take));
            page(&listed.unwrap())
        };

        assert_eq!(list(0, None), ("a,c,d".into(), false));
        assert_eq!(list(0, Some(2)), ("a,c".into(), true));
        assert_eq!(list(1, Some(2)), ("c,d".into(), false));
        assert_eq!(list(2, Some(usize::MAX)), ("d".into(), false));
        assert_eq!(list(9, Some(2)), (String::new(), false));
    }

    /// The kind is read before the page is cut, so a page of events is
    /// full whatever stands between them; a file that does not read as an
    /// iCalendar is kept for the caller to name.
    #[test]
    fn events_are_filtered_by_kind_then_paged() {
        let (event, todo) = (ical("VEVENT"), ical("VTODO"));
        let mut disk = Disk::new(&[
            ("a.ics", &todo),
            ("b.ics", &event),
            ("c.vcf", CARD),
            ("d.ics", &todo),
            ("e.ics", "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\n"),
            ("f.ics", &event),
        ]);
        let kind = Some(PimComponentKind::Event);
        let page = |skip, take| PimEventScope::Page { skip, take };

        assert_eq!(disk.listed(kind, page(0, Some(2))), ("b,e".into(), true));
        assert_eq!(disk.listed(kind, page(2, Some(2))), ("f".into(), false));
        let todo = Some(PimComponentKind::Todo);
        assert_eq!(disk.listed(todo, page(0, None)), ("a,d,e".into(), false));
        assert_eq!(
            disk.listed(None, page(0, None)),
            ("a,b,d,e,f".into(), false)
        );
    }

    /// The kind is read by parsing: a to-do written in any way the parser
    /// takes holds no place among the events, and one it refuses is kept
    /// for the caller to name.
    #[test]
    fn a_to_do_is_told_from_an_event_however_it_is_written() {
        let todo = ical("VTODO");
        let opening = "BEGIN:VTODO\r\n";
        let read = [
            ("a_mark.ics", format!("\u{feff}{todo}")),
            ("b_space.ics", format!(" {todo}")),
            (
                "c_folded.ics",
                todo.replace(opening, "BEGIN:VT\r\n ODO\r\n"),
            ),
            (
                "d_params.ics",
                todo.replace(opening, "BEGIN;X-A=b:VTODO\r\n"),
            ),
            ("e_two.ics", format!("{todo}{todo}")),
        ];
        let unread = [
            (
                "f_colon.ics",
                todo.replace(opening, "BEGIN:VTODO\r\nNO COLON\r\n"),
            ),
            ("g_stray.ics", format!("STRAY\r\n{todo}")),
        ];
        let files = read.iter().chain(&unread);
        let mut files: Vec<_> = files.map(|(name, text)| (*name, text.as_str())).collect();
        let event = ical("VEVENT");
        files.push(("z.ics", &event));

        let mut disk = Disk::new(&files);
        let kind = Some(PimComponentKind::Event);
        let page = PimEventScope::Page {
            skip: 0,
            take: None,
        };
        let listed = disk.listed(kind, page);
        assert_eq!(listed, ("f_colon,g_stray,z".into(), false));
    }

    /// No series is expanded: the caller compares what it is given.
    #[test]
    fn a_window_and_a_uid_answer_every_item_of_the_kind() {
        let (event, todo) = (ical("VEVENT"), ical("VTODO"));
        let mut disk = Disk::new(&[("a.ics", &event), ("b.ics", &todo), ("c.ics", &event)]);
        let kind = Some(PimComponentKind::Event);
        let at: DateTime<Utc> = DateTime::UNIX_EPOCH;
        let window = PimEventWindow {
            start: Some(at),
            end: Some(at),
            zone: None,
        };

        let listed = disk.listed(kind, PimEventScope::Window(window));
        assert_eq!(listed, ("a,c".into(), false));
        let listed = disk.listed(kind, PimEventScope::Uid("other"));
        assert_eq!(listed, ("a,c".into(), false));
    }

    /// An unread file holds no place: its error comes with the first page
    /// alone, and with a window or a `UID`.
    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_is_named_once() {
        use std::os::unix::fs::PermissionsExt;

        let event = ical("VEVENT");
        let mut disk = Disk::new(&[
            ("a.vcf", CARD),
            ("b.vcf", CARD),
            ("c.vcf", CARD),
            ("a.ics", &event),
            ("b.ics", &event),
        ]);
        for name in ["b.vcf", "b.ics"] {
            let path = disk.root.path().join("work").join(name);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read(&path).is_ok() {
                return;
            }
        }

        let Disk { app, backends, .. } = &mut disk;
        let first = app.card_list(backends, &cards("work", 0, Some(1))).unwrap();
        assert_eq!(page(&first), ("a".into(), true));
        assert_eq!(first.errors[0].0.as_deref(), Some("b"));
        assert_eq!(first.errors[0].1.code.name(), "card-unreadable");
        let next = app.card_list(backends, &cards("work", 1, Some(1))).unwrap();
        assert_eq!(page(&next), ("c".into(), false));
        assert!(next.errors.is_empty());

        let params = PimEventListParams {
            scope: PimEventScope::Uid("other"),
            ..events("work")
        };
        let listed = app.event_list(backends, &params).unwrap();
        assert_eq!(listed.errors.len(), 1);
        assert_eq!(listed.errors[0].1.code.name(), "event-unreadable");
    }

    /// What it does not serve says why, in the 50 characters a table
    /// takes; a search left out is the caller's, over the listing.
    #[test]
    fn the_capabilities_say_what_is_not_served() {
        let config = VdirPimConfig::default();
        for (capability, support) in VdirPimConfig::CAPABILITIES {
            let note = support.note().unwrap_or_default();
            assert!(note.chars().count() <= 50, "{capability}: {note}");
            assert_eq!(config.support(*capability), Some(*support), "{capability}");
        }

        let served = |capability| {
            config
                .support(capability)
                .is_some_and(PimSupport::is_served)
        };
        assert!(served(PimCapability::CardUpdate));
        assert!(!served(PimCapability::CardUpdateIfMatch));
        assert!(!served(PimCapability::EventDeleteIfMatch));
        assert!(!served(PimCapability::EventSearch));
        assert_eq!(config.support(PimCapability::CardSearch), None);
        assert_eq!(config.support(PimCapability::MailboxList), None);
    }
}
