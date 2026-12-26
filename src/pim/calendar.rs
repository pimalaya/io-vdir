//! # Calendars
//!
//! The calendar capabilities of [`VdirPimConfig`]: the collections of a
//! home directory as calendars, and their `.ics` files as events. An
//! iCalendar is parsed to tell the kind it holds, no more.

use ical::{component::IcalComponentName, tree::cst::IcalCst};
use io_free::io::Io;
use io_pim::{
    calendar::{
        PimCalendarCreate, PimCalendarDelete, PimCalendarList, PimCalendarUpdate, PimComponentKind,
        PimEventAdd, PimEventAddParams, PimEventDelete, PimEventDeleteParams, PimEventGet,
        PimEventList, PimEventListParams, PimEventScope, PimEventSearch, PimEventUpdate,
        PimEventUpdateParams,
    },
    collection::{
        PimCollectionCreateParams, PimCollectionCreated, PimCollectionDeleteParams,
        PimCollectionDeleted, PimCollectionListParams, PimCollectionUpdateParams,
        PimCollectionUpdated, PimCollections, PimItemAdded, PimItemDeleted, PimItemGetParams,
        PimItemRead, PimItemUpdated, PimItems,
    },
    error::Result,
};

use crate::{
    client::VdirClientIo,
    coroutine::VdirIo,
    pim::{VdirPimConfig, VdirPimDomain, VdirPimSession},
};

impl<V: VdirIo> PimCalendarList<V> for VdirPimConfig {
    /// Every collection of the root, as
    /// [`addressbook_list`](io_pim::contact::PimAddressbookList::addressbook_list)
    /// gives them.
    async fn calendar_list(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        _params: &PimCollectionListParams,
    ) -> Result<PimCollections> {
        VdirPimDomain::Calendar.collection_list(io, session).await
    }
}

impl<V: VdirClientIo> PimCalendarCreate<V> for VdirPimConfig {
    /// Creates the directory under the id given, else under the name,
    /// refusing one that exists.
    async fn calendar_create(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimCollectionCreateParams<'_>,
    ) -> Result<PimCollectionCreated> {
        let domain = VdirPimDomain::Calendar;
        domain.collection_create(io, session, params).await
    }
}

impl<V: VdirClientIo> PimCalendarUpdate<V> for VdirPimConfig {
    /// Writes the metadata files over what they hold, one cleared being
    /// removed.
    async fn calendar_update(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimCollectionUpdateParams<'_>,
    ) -> Result<PimCollectionUpdated> {
        let domain = VdirPimDomain::Calendar;
        domain.collection_update(io, session, params).await
    }
}

impl<V: VdirIo> PimCalendarDelete<V> for VdirPimConfig {
    /// Removes the directory with everything inside, cards included.
    async fn calendar_delete(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimCollectionDeleteParams<'_>,
    ) -> Result<PimCollectionDeleted> {
        let domain = VdirPimDomain::Calendar;
        domain.collection_delete(io, session, params).await
    }
}

impl<V: VdirIo> PimEventList<V> for VdirPimConfig {
    /// Reads the whole collection by file name, keeps the items that may
    /// hold the kind asked, then cuts the page over them; the errors of
    /// the files unread come with the first page.
    ///
    /// A window and a `UID` answer every item of the kind and every error,
    /// the binding expanding no series.
    async fn event_list(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimEventListParams<'_>,
    ) -> Result<PimItems> {
        let PimEventListParams {
            calendar,
            kind,
            scope,
        } = *params;
        let (skip, take) = match scope {
            PimEventScope::Page { skip, take } => (skip, take),
            PimEventScope::Window(_) | PimEventScope::Uid(_) => (0, None),
        };
        let domain = VdirPimDomain::Calendar;
        let read = domain.items(io, session, calendar).await?;
        let holds = |contents: &[u8]| kind.is_none_or(|kind| may_hold(contents, kind));
        Ok(domain.page(calendar, read, holds, skip, take))
    }
}

impl<V: VdirIo> PimEventGet<V> for VdirPimConfig {
    /// Reads the file of the id, whatever its extension: a caller tells a
    /// card from an event as it does a to-do.
    async fn event_get(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimItemGetParams<'_>,
    ) -> Result<PimItemRead> {
        let PimItemGetParams { collection, id } = *params;
        let domain = VdirPimDomain::Calendar;
        let path = domain.collection_path(io, session, collection).await?;
        domain.item_get(io, &path, collection, id).await
    }
}

impl<V: VdirClientIo> PimEventAdd<V> for VdirPimConfig {
    /// Stores the event under a random UUID, which is its id: the name
    /// asked is not read.
    async fn event_add(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimEventAddParams<'_>,
    ) -> Result<PimItemAdded> {
        let domain = VdirPimDomain::Calendar;
        domain.item_add(io, session, &params.item).await
    }
}

impl<V: VdirClientIo> PimEventUpdate<V> for VdirPimConfig {
    /// Replaces the file once located, its extension kept.
    async fn event_update(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimEventUpdateParams<'_>,
    ) -> Result<PimItemUpdated> {
        let domain = VdirPimDomain::Calendar;
        domain.item_update(io, session, &params.item).await
    }
}

impl<V: VdirIo> PimEventDelete<V> for VdirPimConfig {
    /// Removes the file of the id, whatever its extension.
    async fn event_delete(
        &self,
        io: Io<V>,
        session: &mut VdirPimSession,
        params: &PimEventDeleteParams<'_>,
    ) -> Result<PimItemDeleted> {
        let domain = VdirPimDomain::Calendar;
        domain.item_delete(io, session, &params.item).await
    }
}

/// Unsupported: a caller matches the events it lists.
impl<V> PimEventSearch<V> for VdirPimConfig {}

/// Whether `contents` holds a component of `kind`, or does not read as an
/// iCalendar: a listing keeps it then, for the caller to name what it
/// could not read.
fn may_hold(contents: &[u8], kind: PimComponentKind) -> bool {
    let Ok(cst) = IcalCst::parse(contents) else {
        return true;
    };
    let components = cst.decode().components;
    let mut kinds = components.iter().map(|held| component_kind(&held.name));
    kinds.any(|held| held == Some(kind))
}

/// The kind a component of this name is of, `None` for a time zone.
fn component_kind(name: &IcalComponentName<'_>) -> Option<PimComponentKind> {
    let is = |known: &str| name.eq_ignore_ascii_case(known);

    match () {
        _ if is("VEVENT") => Some(PimComponentKind::Event),
        _ if is("VTODO") => Some(PimComponentKind::Todo),
        _ if is("VJOURNAL") => Some(PimComponentKind::Journal),
        _ if is("VTIMEZONE") => None,
        _ => Some(PimComponentKind::Other),
    }
}
