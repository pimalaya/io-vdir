//! # PIM
//!
//! Vdir as a backend of io-pim's contract, for contacts and, with the
//! `ical` feature, for calendars: [`VdirPimConfig`] lists, creates,
//! updates and deletes the collections of a home directory, and lists,
//! reads, adds, updates and deletes their items, over the filesystem and
//! random requests of the library. Its session, [`VdirPimSession`], holds
//! the root alone: it opens and closes nothing, each call reading the disk
//! anew. Without `ical`, the calendar capabilities are refused and left
//! out of the declaration.
//!
//! A vdir collection says nothing of what it holds: the same directory is
//! listed as an address book and as a calendar. What tells them apart is
//! the capability called, its domain ([`VdirPimDomain`]) picking the files
//! it reads and writes (`.vcf`, `.ics`), the texts and the codes. No card
//! is parsed, and an iCalendar only to tell the kind it holds.
//!
//! An item carries no version, so a write naming one is refused, and none
//! is searched: a caller matches the items it lists. A listing of events
//! takes a window or a `UID` as every item of the kind asked, the caller
//! expanding the series and comparing.

#[cfg(feature = "ical")]
mod calendar;

use core::result;

use alloc::{
    format,
    string::{String, ToString},
};

use io_free::io::Io;
use io_fs::{FsAsk, FsError, path::FsKind};
use io_pim::{
    capability::{
        PimCapabilities, PimCapability as C,
        PimSupport::{self, Full, None as Not},
    },
    collection::{
        PimCollection, PimCollectionCreateParams, PimCollectionCreated, PimCollectionDeleteParams,
        PimCollectionDeleted, PimCollectionListParams, PimCollectionUpdateParams,
        PimCollectionUpdated, PimCollections, PimItem, PimItemAddParams, PimItemAdded,
        PimItemDeleteParams, PimItemDeleted, PimItemGetParams, PimItemListParams, PimItemRead,
        PimItemUpdateParams, PimItemUpdated, PimItems,
    },
    contact::{
        PimAddressbookCreate, PimAddressbookDelete, PimAddressbookList, PimAddressbookUpdate,
        PimCardAdd, PimCardDelete, PimCardGet, PimCardList, PimCardSearch, PimCardUpdate,
    },
    error::{PimError, PimErrorCode, Result},
    session::{PimBackend, PimSession, PimSessionOpen},
};
use secrecy::SecretString;

use crate::{
    client::{VdirClientIo, error::VdirClientError},
    collection::{
        VdirCollection, create::vdir_collection_create, delete::vdir_collection_delete,
        list::vdir_collection_list, update::vdir_collection_update,
    },
    coroutine::{VdirFsError, VdirIo, at},
    item::{
        VdirItem, VdirItemEntry, VdirItemKind, VdirRandom,
        copy::VdirItemCopyError,
        delete::{VdirItemDeleteError, vdir_item_delete},
        get::{VdirItemGetError, vdir_item_get},
        list::vdir_item_list_read_readable,
        locate::{VdirItemLocateError, VdirItemLocateOutput, vdir_item_locate},
        r#move::VdirItemMoveError,
        read::VdirItemReadOutput,
        store::{VdirItemStoreMode, vdir_item_store},
    },
    path::{VdirPath, is_dir_name},
};

/// Why a write naming a version is not served.
const NO_VERSION: &str = "the backend exposes no version to compare";

/// The vdir backend: the home directory holding the collections, served
/// as address books and as calendars alike.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct VdirPimConfig {
    /// The directory whose subdirectories are the collections.
    pub root: VdirPath,
}

/// What the capabilities run on: the home directory. The caller may run
/// any command of [`VdirRun`](crate::client::VdirRun) under it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct VdirPimSession {
    /// The directory whose subdirectories are the collections.
    pub root: VdirPath,
}

impl VdirPimSession {
    /// The directory of the collection `id`, none unless `id` is one
    /// directory name ([`is_dir_name`]) and a directory is there, symbolic
    /// links followed.
    ///
    /// A listing reads a missing directory as an empty one, a store
    /// creates it and a deletion removes whatever its path reaches: a
    /// caller running those commands itself asks this first.
    pub async fn collection_dir<V: VdirIo>(
        &self,
        io: Io<V>,
        id: &str,
    ) -> result::Result<Option<VdirPath>, VdirFsError> {
        if !is_dir_name(id) {
            return Ok(None);
        }

        let path = self.root.join(id);
        match io.path_meta(path.as_str()).await {
            Ok(meta) if meta.kind == FsKind::Dir => Ok(Some(path)),
            Err(FsError::Interrupted) => Err(at(&path)(FsError::Interrupted)),
            _ => Ok(None),
        }
    }
}

impl PimSession for VdirPimSession {}

impl PimBackend for VdirPimConfig {
    type Session = VdirPimSession;
}

/// Opens and closes nothing: a missing root lists no collection.
impl<V> PimSessionOpen<V> for VdirPimConfig {
    async fn session_open(
        &self,
        _io: Io<V>,
        _secret: Option<SecretString>,
    ) -> Result<VdirPimSession> {
        let root = self.root.clone();
        Ok(VdirPimSession { root })
    }

    async fn session_close(&self, _io: Io<V>, _session: VdirPimSession) -> Result<()> {
        Ok(())
    }
}

/// Vdir, the calendars left out without the `ical` feature.
impl PimCapabilities for VdirPimConfig {
    const CAPABILITIES: &'static [(C, PimSupport)] = &[
        (C::AddressbookList, Full),
        (C::AddressbookCreate, Full),
        (C::AddressbookCreateId, Full),
        (C::AddressbookUpdate, Full),
        (C::AddressbookDelete, Full),
        (C::AddressbookUpdateDescription, Full),
        (C::AddressbookUpdateColor, Full),
        (C::CardList, Full),
        (C::CardRead, Full),
        (C::CardAdd, Full),
        (C::CardUpdate, Full),
        (C::CardDelete, Full),
        (C::CardUpdateIfMatch, Not(NO_VERSION)),
        (C::CardDeleteIfMatch, Not(NO_VERSION)),
        #[cfg(feature = "ical")]
        (C::CalendarList, Full),
        #[cfg(feature = "ical")]
        (C::CalendarCreate, Full),
        #[cfg(feature = "ical")]
        (C::CalendarCreateId, Full),
        #[cfg(feature = "ical")]
        (C::CalendarUpdate, Full),
        #[cfg(feature = "ical")]
        (C::CalendarDelete, Full),
        #[cfg(feature = "ical")]
        (C::CalendarUpdateDescription, Full),
        #[cfg(feature = "ical")]
        (C::CalendarUpdateColor, Full),
        #[cfg(feature = "ical")]
        (C::EventList, Full),
        #[cfg(feature = "ical")]
        (C::EventRead, Full),
        #[cfg(feature = "ical")]
        (
            C::EventSearch,
            Not("a pimdir store's search index answers it"),
        ),
        #[cfg(feature = "ical")]
        (C::EventAdd, Full),
        #[cfg(feature = "ical")]
        (C::EventUpdate, Full),
        #[cfg(feature = "ical")]
        (C::EventDelete, Full),
        #[cfg(feature = "ical")]
        (C::EventUpdateIfMatch, Not(NO_VERSION)),
        #[cfg(feature = "ical")]
        (C::EventDeleteIfMatch, Not(NO_VERSION)),
        #[cfg(feature = "ical")]
        (
            C::EventAddOnlineMeeting,
            Not("the sync engine of a pimdir store creates it"),
        ),
        #[cfg(feature = "ical")]
        (
            C::EventUpdateSendUpdates,
            Not("it notifies nobody, the gcal backend does"),
        ),
    ];
}

impl<V: VdirIo> PimAddressbookList<V> for VdirPimConfig {
    /// Every collection of the root by directory name, that name standing
    /// for a missing display name. None is the default one.
    async fn addressbook_list(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        _params: &PimCollectionListParams,
    ) -> Result<PimCollections> {
        VdirPimDomain::Contact.collection_list(io, session).await
    }
}

impl<V: VdirClientIo> PimAddressbookCreate<V> for VdirPimConfig {
    /// Creates the directory under the id given, else under the name,
    /// refusing one that exists: the library would write over its metadata
    /// files.
    async fn addressbook_create(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimCollectionCreateParams<'_>,
    ) -> Result<PimCollectionCreated> {
        let domain = VdirPimDomain::Contact;
        domain.collection_create(io, session, params).await
    }
}

impl<V: VdirClientIo> PimAddressbookUpdate<V> for VdirPimConfig {
    /// Writes the metadata files over what they hold, one cleared being
    /// removed.
    async fn addressbook_update(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimCollectionUpdateParams<'_>,
    ) -> Result<PimCollectionUpdated> {
        let domain = VdirPimDomain::Contact;
        domain.collection_update(io, session, params).await
    }
}

impl<V: VdirIo> PimAddressbookDelete<V> for VdirPimConfig {
    /// Removes the directory with everything inside, events included.
    async fn addressbook_delete(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimCollectionDeleteParams<'_>,
    ) -> Result<PimCollectionDeleted> {
        let domain = VdirPimDomain::Contact;
        domain.collection_delete(io, session, params).await
    }
}

impl<V: VdirIo> PimCardList<V> for VdirPimConfig {
    /// Reads the whole collection by file name, then cuts the page over
    /// the cards read; the errors of the others come with the first page.
    async fn card_list(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimItemListParams<'_>,
    ) -> Result<PimItems> {
        let PimItemListParams {
            collection,
            skip,
            take,
        } = *params;
        let domain = VdirPimDomain::Contact;
        let read = domain.items(io, session, collection).await?;
        Ok(domain.page(collection, read, |_| true, skip, take))
    }
}

impl<V: VdirIo> PimCardGet<V> for VdirPimConfig {
    /// Reads the `.vcf` file of the id, an `.ics` one being no card.
    async fn card_get(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimItemGetParams<'_>,
    ) -> Result<PimItemRead> {
        let PimItemGetParams { collection, id } = *params;
        let domain = VdirPimDomain::Contact;
        let path = domain.collection_path(io, session, collection).await?;
        domain.item_kind(io, &path, collection, id).await?;
        domain.item_get(io, &path, collection, id).await
    }
}

impl<V: VdirClientIo> PimCardAdd<V> for VdirPimConfig {
    /// Stores the card under a random UUID, which is its id.
    async fn card_add(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimItemAddParams<'_>,
    ) -> Result<PimItemAdded> {
        VdirPimDomain::Contact.item_add(io, session, params).await
    }
}

impl<V: VdirClientIo> PimCardUpdate<V> for VdirPimConfig {
    /// Replaces the card once located, a store creating the one it does
    /// not find.
    async fn card_update(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimItemUpdateParams<'_>,
    ) -> Result<PimItemUpdated> {
        let domain = VdirPimDomain::Contact;
        domain.item_update(io, session, params).await
    }
}

impl<V: VdirIo> PimCardDelete<V> for VdirPimConfig {
    /// Removes the `.vcf` file of the id, an `.ics` one being no card.
    async fn card_delete(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimItemDeleteParams<'_>,
    ) -> Result<PimItemDeleted> {
        let domain = VdirPimDomain::Contact;
        domain.item_delete(io, session, params).await
    }
}

/// Unsupported: a caller matches the cards it lists.
impl<V> PimCardSearch<V> for VdirPimConfig {}

/// What a collection is read as, which decides the files, the texts and
/// the codes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VdirPimDomain {
    /// An address book, its `.vcf` files the cards.
    Contact,
    /// A calendar, its `.ics` files the events.
    Calendar,
}

impl VdirPimDomain {
    /// The error of a command the caller ran itself, worded as it is: an
    /// item its collection does not hold, or under an id none can have, is
    /// not found, and any other failure is the backend's.
    pub fn error(self, err: VdirClientError) -> PimError {
        let code = match is_missing(&err) {
            true => self.item_not_found_code(),
            false => PimErrorCode::Backend,
        };
        PimError::originated(code, err)
    }

    /// The kind of the items it lists and adds.
    fn kind(self) -> VdirItemKind {
        match self {
            Self::Contact => VdirItemKind::Vcard,
            Self::Calendar => VdirItemKind::Ical,
        }
    }

    /// A collection, at the start of a text.
    fn collection_name(self) -> &'static str {
        match self {
            Self::Contact => "Addressbook",
            Self::Calendar => "Calendar",
        }
    }

    fn item_not_found_code(self) -> PimErrorCode {
        match self {
            Self::Contact => PimErrorCode::CardNotFound,
            Self::Calendar => PimErrorCode::EventNotFound,
        }
    }

    fn unreadable_code(self) -> PimErrorCode {
        match self {
            Self::Contact => PimErrorCode::CardUnreadable,
            Self::Calendar => PimErrorCode::EventUnreadable,
        }
    }

    /// The failure of the collection `id` the root does not hold.
    fn collection_not_found(self, id: &str) -> PimError {
        let code = match self {
            Self::Contact => PimErrorCode::AddressbookNotFound,
            Self::Calendar => PimErrorCode::CalendarNotFound,
        };
        let name = self.collection_name();
        PimError::new(code, format!("{name} `{id}` not found"))
    }

    /// The refusal to create the collection `id` the root holds.
    fn collection_duplicate(self, id: &str) -> PimError {
        let (code, name) = match self {
            Self::Contact => (PimErrorCode::AddressbookDuplicate, "address book"),
            Self::Calendar => (PimErrorCode::CalendarDuplicate, "calendar"),
        };
        let text = format!("Cannot create {name} `{id}`: it exists already");
        PimError::new(code, text)
    }

    /// The directory name of the collection to create, `id` else `name`:
    /// one that is not one directory name is refused, as it would reach
    /// out of the root or below one of its collections.
    fn dir_name<'a>(self, id: Option<&'a str>, name: &'a str) -> Result<&'a str> {
        let collection = self.collection_name();
        let refused = |text| Err(PimError::new(PimErrorCode::Backend, text));

        if self == Self::Contact && name.is_empty() {
            return refused(format!("{collection} name cannot be empty"));
        }

        let (id, what) = match id {
            Some(id) => (id, "id"),
            None => (name, "name"),
        };

        match is_dir_name(id) {
            true => Ok(id),
            false => refused(format!(
                "{collection} {what} `{id}` is not one directory name"
            )),
        }
    }

    /// The failure of a request on the item `id` of `collection`, not
    /// found when the collection holds none.
    fn item_error(self, collection: &str, id: &str, err: VdirClientError) -> PimError {
        match is_missing(&err) {
            true => self.item_not_found(collection, id, self.error(err)),
            false => self.error(err),
        }
    }

    /// The failure of the item `id` that `collection` does not hold.
    fn item_not_found(self, collection: &str, id: &str, err: PimError) -> PimError {
        let text = match self {
            Self::Contact => format!("Card `{id}` not found in address book `{collection}`"),
            Self::Calendar => format!("Event `{id}` not found in calendar `{collection}`"),
        };
        err.wrap(self.item_not_found_code(), text)
    }

    /// The failure of the read of the item `id` of `collection`: a file
    /// located but not read is unreadable.
    fn read_error(self, collection: &str, id: &str, err: VdirItemGetError) -> PimError {
        let located = !matches!(err, VdirItemGetError::Locate(_));
        let err = VdirClientError::from(err);

        if is_missing(&err) {
            return self.item_error(collection, id, err);
        }

        let (code, text) = match self {
            Self::Contact => (
                self.unreadable_code(),
                format!("Cannot read card `{id}` in address book `{collection}`"),
            ),
            Self::Calendar => (
                match located {
                    true => self.unreadable_code(),
                    false => PimErrorCode::Backend,
                },
                format!("Read item `{id}` from calendar `{collection}`"),
            ),
        };
        self.error(err).wrap(code, text)
    }

    /// The error of the file `entry` a listing could not read.
    fn entry_error(self, entry: VdirItemEntry, err: FsError) -> (Option<String>, PimError) {
        let text = match self {
            Self::Contact => "Cannot read the card file".to_string(),
            Self::Calendar => format!("Cannot read item file {}", entry.path),
        };
        let code = self.unreadable_code();
        let err = PimError::originated(code, err).wrap(code, text);
        (Some(entry.id), err)
    }

    /// The item of `collection` a file holds.
    fn item(self, collection: &str, item: VdirItem) -> PimItem {
        PimItem {
            id: item.id().unwrap_or_default().to_string(),
            collection: collection.to_string(),
            etag: None,
            contents: Some(item.contents),
            summary: None,
        }
    }

    /// The page of `read` past `skip`, `take` items at most: the files of
    /// the domain whose contents `keep` keeps, by path.
    ///
    /// The collection being read whole before the page is cut, a file
    /// unread holds no place: its error comes with the first page. One
    /// gone since the listing is no item.
    fn page(
        self,
        collection: &str,
        read: VdirItemReadOutput,
        keep: impl Fn(&[u8]) -> bool,
        skip: usize,
        take: Option<usize>,
    ) -> PimItems {
        let VdirItemReadOutput { items, unreadable } = read;
        let kind = self.kind();

        let items = items.into_iter().filter(|item| item.kind == kind);
        let mut items = items.filter(|item| keep(&item.contents)).skip(skip);
        let page = items.by_ref().take(take.unwrap_or(usize::MAX));
        let page = page.map(|item| self.item(collection, item)).collect();
        let more = items.next().is_some();

        let errors = unreadable.into_iter().filter(|(entry, err)| {
            skip == 0 && entry.kind == kind && !matches!(err, FsError::NotFound)
        });
        let errors = errors.map(|(entry, err)| self.entry_error(entry, err));

        PimItems {
            items: page,
            more,
            errors: errors.collect(),
            ..Default::default()
        }
    }

    /// The directory of the collection `id`, refused when the root holds
    /// none of that name.
    async fn collection_path<V: VdirIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        id: &str,
    ) -> Result<VdirPath> {
        let path = session.collection_dir(io, id).await.map_err(fs_error)?;
        path.ok_or_else(|| self.collection_not_found(id))
    }

    async fn collection_list<V: VdirIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
    ) -> Result<PimCollections> {
        let listed = vdir_collection_list(io, &session.root).await;
        let listed = listed.map_err(|err| self.error(err.into()))?;
        let collections = listed.into_iter().map(|collection| {
            let id = collection.id().to_string();
            PimCollection {
                name: collection.display_name.unwrap_or_else(|| id.clone()),
                id,
                description: collection.description,
                color: collection.color,
                default: false,
            }
        });

        Ok(PimCollections {
            collections: collections.collect(),
        })
    }

    async fn collection_create<V: VdirClientIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        params: &PimCollectionCreateParams<'_>,
    ) -> Result<PimCollectionCreated> {
        let id = self.dir_name(params.id, params.name)?;
        let taken = session.collection_dir(io, id).await.map_err(fs_error)?;

        if taken.is_some() {
            return Err(self.collection_duplicate(id));
        }

        let collection = VdirCollection {
            path: session.root.join(id),
            display_name: Some(params.name.to_string()),
            description: params.description.map(ToString::to_string),
            color: params.color.map(ToString::to_string),
        };
        let random = self.draw(io).await?;
        let created = vdir_collection_create(io, &collection, &random).await;
        created.map_err(|err| self.error(err.into()))?;

        Ok(PimCollectionCreated {
            id: id.to_string(),
            ..Default::default()
        })
    }

    async fn collection_update<V: VdirClientIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        params: &PimCollectionUpdateParams<'_>,
    ) -> Result<PimCollectionUpdated> {
        let id = params.id;
        let path = self.collection_path(io, session, id).await?;
        let listed = vdir_collection_list(io, &session.root).await;
        let listed = listed.map_err(|err| self.error(err.into()))?;
        let mut collections = listed.into_iter();
        let current = collections.find(|collection| collection.path == path);
        let mut collection = current.ok_or_else(|| self.collection_not_found(id))?;

        if let Some(name) = params.name {
            collection.display_name = Some(name.to_string());
        }

        if let Some(description) = params.description {
            collection.description = description.map(ToString::to_string);
        }

        if let Some(color) = params.color {
            collection.color = color.map(ToString::to_string);
        }

        let random = self.draw(io).await?;
        let updated = vdir_collection_update(io, &collection, &random).await;
        updated.map_err(|err| self.error(err.into()))?;
        Ok(PimCollectionUpdated)
    }

    async fn collection_delete<V: VdirIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        params: &PimCollectionDeleteParams<'_>,
    ) -> Result<PimCollectionDeleted> {
        let path = self.collection_path(io, session, params.id).await?;
        let deleted = vdir_collection_delete(io, &path).await;
        deleted.map_err(|err| self.error(err.into()))?;
        Ok(PimCollectionDeleted)
    }

    /// Every item of `collection` read, those of the other domain
    /// included.
    async fn items<V: VdirIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        collection: &str,
    ) -> Result<VdirItemReadOutput> {
        let path = self.collection_path(io, session, collection).await?;
        let read = vdir_item_list_read_readable(io, &path).await;
        read.map_err(|err| self.error(err.into()))
    }

    /// The kind of the file the item `id` of `collection`, at `path`, is
    /// written over: its own for an event, a vCard for a card, an id
    /// naming an iCalendar being no card.
    async fn item_kind<V: VdirIo>(
        self,
        io: Io<V>,
        path: &VdirPath,
        collection: &str,
        id: &str,
    ) -> Result<VdirItemKind> {
        let located = vdir_item_locate(io, path, id).await;
        let VdirItemLocateOutput { kind, .. } =
            located.map_err(|err| self.item_error(collection, id, err.into()))?;

        if self == Self::Contact && kind != VdirItemKind::Vcard {
            let text = format!("The item `{id}` is no vCard");
            let err = PimError::new(PimErrorCode::CardNotFound, text);
            return Err(self.item_not_found(collection, id, err));
        }

        Ok(kind)
    }

    async fn item_get<V: VdirIo>(
        self,
        io: Io<V>,
        path: &VdirPath,
        collection: &str,
        id: &str,
    ) -> Result<PimItemRead> {
        let item = vdir_item_get(io, path, id).await;
        let item = item.map_err(|err| self.read_error(collection, id, err))?;

        Ok(PimItemRead {
            item: self.item(collection, item),
            ..Default::default()
        })
    }

    async fn item_add<V: VdirClientIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        params: &PimItemAddParams<'_>,
    ) -> Result<PimItemAdded> {
        let path = self.collection_path(io, session, params.collection).await?;
        let kind = self.kind();
        let id = self
            .item_store(io, &path, None, kind, params.contents)
            .await?;

        Ok(PimItemAdded {
            id,
            ..Default::default()
        })
    }

    async fn item_update<V: VdirClientIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        params: &PimItemUpdateParams<'_>,
    ) -> Result<PimItemUpdated> {
        let PimItemUpdateParams { collection, id, .. } = *params;
        version_refuse(params.if_match)?;

        let path = self.collection_path(io, session, collection).await?;
        let kind = self.item_kind(io, &path, collection, id).await?;
        self.item_store(io, &path, Some(id), kind, params.contents)
            .await?;
        Ok(PimItemUpdated::default())
    }

    async fn item_delete<V: VdirIo>(
        self,
        io: Io<V>,
        session: &VdirPimSession,
        params: &PimItemDeleteParams<'_>,
    ) -> Result<PimItemDeleted> {
        let PimItemDeleteParams { collection, id, .. } = *params;
        version_refuse(params.if_match)?;

        let path = self.collection_path(io, session, collection).await?;

        if self == Self::Contact {
            self.item_kind(io, &path, collection, id).await?;
        }

        let deleted = vdir_item_delete(io, &path, id).await;
        deleted.map_err(|err| self.item_error(collection, id, err.into()))?;
        Ok(PimItemDeleted::default())
    }

    /// Writes `contents` as the item `id` of the collection at `path`,
    /// under a random UUID without one, and gives its id.
    async fn item_store<V: VdirClientIo>(
        self,
        io: Io<V>,
        path: &VdirPath,
        id: Option<&str>,
        kind: VdirItemKind,
        contents: &[u8],
    ) -> Result<String> {
        let random = self.draw(io).await?;
        let mode = VdirItemStoreMode::Replace;
        let contents = contents.to_vec();
        let stored = vdir_item_store(io, path, id, kind, contents, mode, &random).await;
        Ok(stored.map_err(|err| self.error(err.into()))?.id)
    }

    /// The random bytes a write names its files after.
    async fn draw<V: VdirClientIo>(self, io: Io<V>) -> Result<VdirRandom> {
        let random = VdirRandom::draw(io).await;
        random.map_err(|err| self.error(err.into()))
    }
}

/// Refuses a write naming a version, a vdir item having none.
fn version_refuse(if_match: Option<&str>) -> Result<()> {
    match if_match {
        Some(_) => {
            let text = "The vdir backend has no ETag, so it cannot honour If-Match";
            Err(PimError::new(PimErrorCode::Backend, text))
        }
        None => Ok(()),
    }
}

/// The error of a request the binding asked itself.
fn fs_error(err: VdirFsError) -> PimError {
    PimError::originated(PimErrorCode::Backend, err)
}

/// Whether the collection holds no item of the id asked, or could hold
/// none.
fn is_missing(err: &VdirClientError) -> bool {
    matches!(
        err,
        VdirClientError::ItemLocate(err)
        | VdirClientError::ItemGet(VdirItemGetError::Locate(err))
        | VdirClientError::ItemDelete(VdirItemDeleteError::Locate(err))
        | VdirClientError::ItemCopy(VdirItemCopyError::Locate(err))
        | VdirClientError::ItemMove(VdirItemMoveError::Locate(err))
            if matches!(
                err,
                VdirItemLocateError::NotFound(_) | VdirItemLocateError::InvalidId(_)
            )
    )
}

/// The calendar capabilities, refused without the `ical` feature.
#[cfg(not(feature = "ical"))]
mod calendar {
    use io_pim::calendar::{
        PimCalendarCreate, PimCalendarDelete, PimCalendarList, PimCalendarUpdate, PimEventAdd,
        PimEventDelete, PimEventGet, PimEventList, PimEventSearch, PimEventUpdate,
    };

    use crate::pim::VdirPimConfig;

    impl<V> PimCalendarList<V> for VdirPimConfig {}
    impl<V> PimCalendarCreate<V> for VdirPimConfig {}
    impl<V> PimCalendarUpdate<V> for VdirPimConfig {}
    impl<V> PimCalendarDelete<V> for VdirPimConfig {}
    impl<V> PimEventList<V> for VdirPimConfig {}
    impl<V> PimEventGet<V> for VdirPimConfig {}
    impl<V> PimEventAdd<V> for VdirPimConfig {}
    impl<V> PimEventUpdate<V> for VdirPimConfig {}
    impl<V> PimEventDelete<V> for VdirPimConfig {}
    impl<V> PimEventSearch<V> for VdirPimConfig {}
}

#[cfg(all(test, not(feature = "ical")))]
mod tests {
    use io_pim::capability::PimDomain;

    use crate::pim::*;

    /// A build without `ical` declares the contacts alone.
    #[test]
    fn calendars_are_left_out_without_their_feature() {
        let rows = VdirPimConfig::CAPABILITIES;
        assert!(rows.iter().any(|(row, _)| *row == C::CardList));
        let contacts = |row: C| row.domain() == PimDomain::Contact;
        assert!(rows.iter().all(|(row, _)| contacts(*row)));
    }
}
