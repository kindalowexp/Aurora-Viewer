//! What a frame of the Studio reads, kept from one frame to the next so
//! that the window costs little with a big inventory open (Aurora's own):
//! the worn outfit, its places, the side panel's lists, the history's
//! recalls and where each item shows (`model::cache::Outfit`, read again
//! only once the inventory, a worn point or the Studio's data changed), what
//! a thread of its own reads of the whole inventory (`reading`), and the
//! wardrobe's list (`wardrobe_list`), built again at once for what the user
//! asks and with each reading for what the inventory does. The View's
//! readers below hand out what is kept, borrowed.

use super::*;
use crate::world::outfit_studio::cache::{self, Outfit, Placed, Rebuild};
use crate::world::outfit_studio::reading::Reading;
use crate::world::outfit_studio::recall::Recall;
use std::collections::BTreeMap;
use std::time::Instant;

/// The worn outfit for this frame, read again only when it changed
/// (`Outfit::refresh`). The frame holds it while `State` lends itself
/// mutably to the window's parts; the next frame finds it alone again.
pub(super) fn outfit(world: &World, data: &Data, revision: u64, st: &mut State) -> Arc<Outfit> {
    if Arc::get_mut(&mut st.outfit).is_none() {
        // still held from a frame before, which never happens: read afresh
        st.outfit = Arc::default();
    }
    if let Some(outfit) = Arc::get_mut(&mut st.outfit) {
        outfit.refresh(&world.inventory, data, revision, world.outfit_attachment_points(), &st.moving);
    }
    Arc::clone(&st.outfit)
}

/// Keeps what the wardrobe shows of the whole inventory up (`Store::follow`):
/// `State::reading` is the last reading, and the frame that takes the next
/// one is asked for when it is ready.
pub(super) fn reading(ctx: &egui::Context, world: &World, outfit: &Outfit, st: &mut State) {
    let wake = {
        let ctx = ctx.clone();
        move || ctx.request_repaint()
    };
    let body = || product::body_of(&world.inventory, outfit);
    let (reading, again) = world.outfit_studio.follow(&world.inventory, (&outfit.set, body), wake);
    st.reading = reading;
    if let Some(wait) = again {
        ctx.request_repaint_after(wait);
    }
}

/// What `State::cache` is kept for: the generation of the inventory last
/// read, the data's revision and the filters.
pub(super) fn list_key(view: &View, st: &State) -> (u64, u64, String) {
    let generation = st.reading.as_ref().map_or(view.inv().generation, |r| r.generation);
    (generation, view.world.outfit_studio.revision(), filter_key(st, view.data))
}

/// What the wardrobe's list was last built for, beside `State::cache`: the
/// search, filter and sort as they were set, the data's revision, the
/// reading of the inventory, the outfit's (`Outfit::changes`), and when; and
/// the inventory's generation its items were last looked for at. Compared as
/// they are, so that no frame builds a key to compare.
pub(super) struct Listed {
    search: String,
    filter: Filter,
    sort: (Sort, bool),
    revision: u64,
    reading: Option<Arc<Reading>>,
    generation: u64,
    outfit: u64,
    at: Instant,
}

/// The wardrobe's items (`wardrobe_items`), shared with the frame rather
/// than copied into it. Built again at once for a new search, filter or
/// sort, a change of the Studio's data, a new reading of the inventory
/// (`reading`) or an item of the list that is gone; for a change of the worn
/// outfit alone, at most once per `cache::LIST_GAP` (a second while the
/// inventory loads), the frame asked for again when the wait is over
/// (`cache::rebuild`). What came into the inventory waits for its reading:
/// listed before, a new product would show as loose pieces, and one put on
/// without its alpha and HUD.
pub(super) fn wardrobe_list(ctx: &egui::Context, view: &View, st: &mut State) -> Arc<[Uuid]> {
    let generation = view.inv().generation;
    let revision = view.world.outfit_studio.revision();
    let outfit = view.outfit.changes();
    let sort = (view.data.view.sort, view.data.view.newest_first);
    let (built, asked, moved) = match (&mut st.listed, &st.cache) {
        (Some(listed), Some((_, list))) => {
            let read = match (&listed.reading, &st.reading) {
                (Some(last), Some(now)) => !Arc::ptr_eq(last, now),
                (None, None) => listed.generation != generation,
                _ => true,
            };
            let gone = listed.generation != generation && !list.iter().all(|id| view.inv().items.contains_key(id));
            listed.generation = generation;
            let set = listed.search != st.search || listed.filter != st.filter || listed.sort != sort || listed.revision != revision;
            let current = st.reading.as_ref().is_none_or(|r| r.generation == generation);
            (Some(listed.at), set || read || gone, current && listed.outfit != outfit)
        }
        _ => (None, true, true),
    };
    let now = Instant::now();
    match cache::rebuild(built, asked, moved, !view.inv().background_idle, now) {
        Rebuild::Now => {
            let items = wardrobe_items(view.inv(), view.data, st, view.worn_set, view.points);
            let list: Arc<[Uuid]> = super::demos::leave_out(view, super::variants::cards(view, st, items)).into();
            st.selection.retain_in(&list);
            st.cache = Some((list_key(view, st), Arc::clone(&list)));
            st.listed = Some(Listed {
                search: st.search.clone(),
                filter: st.filter.clone(),
                sort,
                revision,
                reading: st.reading.clone(),
                generation,
                outfit,
                at: now,
            });
            list
        }
        Rebuild::Later(wait) => {
            ctx.request_repaint_after(wait);
            built_list(st)
        }
        Rebuild::No => built_list(st),
    }
}

/// The wardrobe's list as last built; empty before the first.
fn built_list(st: &State) -> Arc<[Uuid]> {
    st.cache
        .as_ref()
        .map_or_else(|| Arc::from(Vec::new()), |(_, list)| Arc::clone(list))
}

impl<'a> View<'a> {
    /// The outfit as kept in `State`, for what is drawn beside the board:
    /// a dialog, the Categories tab, the pictures under the pointer.
    pub(super) fn kept(world: &'a World, data: &'a Data, pics: &'a Pics<'a>, outfit: &'a Outfit, busy: bool) -> Self {
        Self {
            world,
            data,
            worn: &outfit.worn,
            worn_set: &outfit.set,
            pinned: &outfit.pinned,
            points: outfit.points(),
            pics,
            busy,
            changing: busy,
            textures: world.inventory.can_preview(0),
            outfit,
        }
    }
}

impl View<'_> {
    /// The name of an item, or of a folder, borrowed from the inventory;
    /// empty for neither.
    pub(super) fn name_ref(&self, id: Uuid) -> &str {
        let inv = self.inv();
        inv.items
            .get(&id)
            .map(|it| it.name.as_str())
            .or_else(|| inv.folders.get(&id).map(|f| f.info.name.as_str()))
            .unwrap_or_default()
    }

    /// Where an item shows on the look: its place, and the category of the
    /// user's whose own place shows it instead. Found once per change of
    /// the outfit or the data (`Outfit::placed`).
    pub(super) fn placed(&self, id: Uuid) -> Option<Placed> {
        self.outfit.placed(id, || {
            let it = self.info(id)?;
            let point = self.points.get(&id).copied();
            Some(Placed {
                place: board::place_of(self.data, &it, point).0,
                own: board::own_place(self.data, &it, point),
            })
        })
    }

    /// The worn items of each place (`board::board`), as kept with the
    /// outfit.
    pub(super) fn places(&self) -> &BTreeMap<Place, Vec<Uuid>> {
        self.outfit.places()
    }

    /// The categories shown as places of their own, with their worn items
    /// (`board::own_board`), as kept with the outfit.
    pub(super) fn own(&self) -> &[(CategoryId, Vec<Uuid>)] {
        self.outfit.own()
    }

    /// The worn alpha layers, in Current Outfit order.
    pub(super) fn alphas(&self) -> &[Uuid] {
        self.outfit.alphas()
    }

    /// The worn HUDs with their points, the bridge left out.
    pub(super) fn huds(&self) -> &[(Uuid, u8)] {
        self.outfit.huds()
    }

    /// What going back to the history's moment `index` (in the data's
    /// order) puts on again and takes off (`model::recall::recall`).
    pub(super) fn recall(&self, index: usize) -> Option<&Recall> {
        self.outfit.recall(index)
    }
}
