//! The product cards of the wardrobe (Outfit Studio, Aurora's own; the
//! model is `world::outfit_studio::variants`, the pick panel
//! `product`): one card per product, where its first piece listed stood,
//! named after the product and shown by the version worn, else the one made
//! for the worn body; the pieces the card stands for (its other versions,
//! extras, HUDs, alpha, the user's own copies) get no card of their own,
//! but an extra also worn alone (a hat, a crown) keeps one. A click or a
//! drop on the look wears the card as one change (one Undo): the version
//! for the body when the Studio's switch and the product's folder say so,
//! what goes on with it, its HUD and its alpha; when a size or another
//! choice is left to make, the pick panel opens under the card first.
//! Taking any main piece off takes the whole card off. The card's menu
//! opens the panel, wears one piece only or the card without its HUD or
//! an extra, sets the product's own choice and splits the card again; the
//! selection's bar groups items by hand.

use super::filter::{Kind, Wear};
use super::product::{self, Picked, Preset, Slot};
use super::*;
use crate::world::outfit_studio::roles::{self, Role};
use crate::world::outfit_studio::variants::{Body, Change, Choice, Group, Groups, MAX_VERSIONS, auto_pick, start, wear_items};
use std::borrow::Cow;

/// Versions: the card's menu, the selection's Group button, the switch.
const ICON: &str = "stack-2-filled";
/// Wearing the version for the worn body by itself, as the body is read.
const AUTO_ICON: &str = "user-scan";

/// The pick panel asked for, kept in egui's memory so that the card's menu,
/// which holds no window state, can open it too, with the picks made so far.
#[derive(Clone)]
struct Pick {
    /// The item it opened from: any piece of the card.
    item: Uuid,
    /// The card's or the place's rect, the panel drops under it.
    anchor: Rect,
    /// The frame it was last drawn on: a panel the window did not draw on
    /// the frame before (closed, another tab) is let go.
    shown: u64,
    /// How the card's menu asked to start it.
    preset: Preset,
    /// The picks, once the panel has drawn.
    picked: Option<Picked>,
}

fn pick_key() -> egui::Id {
    egui::Id::unique("outfit_studio_variant_pick")
}

fn frame_nr(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT)
}

/// The product cards of the inventory (`Store::variants`); none while the
/// user keeps every version on a card of its own.
pub(super) fn groups(view: &View) -> Arc<Groups> {
    if view.data.view.separate_variants {
        return Arc::default();
    }
    view.world.outfit_studio.variants(view.inv())
}

/// The frame's choices about an item, made for its whole card
/// (`model::shared`): a place, a category or a star given to the version the
/// card shows holds for the version it puts on. A frame without any also
/// gives the places kept for some versions of a card to the others, once per
/// change of the data (`revision`) or of the cards.
pub(super) fn share(world: &World, data: &Data, revision: u64, st: &mut State, edits: &mut Vec<Edit>) {
    if data.view.separate_variants {
        return;
    }
    let name = |id: Uuid| world.inventory.items.get(&id).map_or("", |it| it.name.as_str());
    if !edits.is_empty() {
        let groups = world.outfit_studio.variants_ready(&world.inventory);
        *edits = for_cards(data, &groups, std::mem::take(edits), name);
        return;
    }
    let groups = world.outfit_studio.variants(&world.inventory);
    let known = |(at, of): &(u64, Arc<Groups>)| *at == revision && Arc::ptr_eq(of, &groups);
    if !st.shared.as_ref().is_some_and(known) {
        let places = model::shared::places_to_share(data, &groups, name);
        edits.extend(places.into_iter().map(|(id, place)| Edit::Place(id, Some(place))));
        st.shared = Some((revision, groups));
    }
}

/// Each choice about an item for every version of its card, the others as
/// they are. A version taken off its fixed place also leaves the categories'
/// own places it was on alone.
fn for_cards<'a>(data: &Data, groups: &Groups, edits: Vec<Edit>, name: impl Fn(Uuid) -> &'a str + Copy) -> Vec<Edit> {
    let mut out = Vec::with_capacity(edits.len());
    for edit in edits {
        match edit.item() {
            Some(id) => {
                for v in model::shared::one_piece(groups, id, name) {
                    out.extend(edit.for_item(v));
                    if matches!(edit, Edit::Place(_, None)) {
                        let own = model::shared::own_places(data, v);
                        out.extend(own.into_iter().map(|c| Edit::Category(v, c, false)));
                    }
                }
            }
            None => out.push(edit),
        }
    }
    out
}

fn slot_of(group: &Group, id: Uuid) -> Option<Slot> {
    product::role(group, id).map(|role| product::slot(group, role))
}

/// The extra whose own card `id` is on (`Extra::alone`), if it is.
pub(super) fn alone_of(group: &Group, id: Uuid) -> Option<usize> {
    match slot_of(group, id) {
        Some(Slot::Alone(at)) => Some(at),
        _ => None,
    }
}

/// The card a panel or a wearing works on: the product's, or an extra's
/// own (a crown worn without the hair).
pub(super) fn panel_group(group: &Group, alone: Option<usize>) -> Option<Cow<'_, Group>> {
    match alone {
        None => Some(Cow::Borrowed(group)),
        Some(at) => group.extras.get(at).map(|e| Cow::Owned(product::extra_card(group, e))),
    }
}

/// The card's name in the panel and the messages: the product's own
/// ("Lumen Hair - Solids"), the extra's word before it on an extra's own
/// card, else the item's name.
pub(super) fn title(view: &View, group: &Group, alone: Option<usize>, id: Uuid) -> String {
    let extra = alone.and_then(|at| group.extras.get(at));
    match (extra, &group.title) {
        (Some(extra), Some(card)) if !extra.label.trim().is_empty() => format!("{} · {card}", extra.label.trim()),
        (None, Some(card)) => card.clone(),
        _ => view.name(id),
    }
}

/// How many versions the card of `id` stands for: 1 for an item alone, the
/// "×N" of the card's badge otherwise.
pub(super) fn count(view: &View, id: Uuid) -> usize {
    let groups = groups(view);
    let Some(group) = groups.card_of(id).filter(|group| my_versions::own_card(view, group, id).is_none()) else {
        return 1;
    };
    match slot_of(group, id) {
        Some(Slot::Card) => group.members.len(),
        Some(Slot::Alone(at)) => group.extras.get(at).map_or(1, |e| e.members.len()),
        _ => 1,
    }
}

/// The tags along the foot of the card `id`'s picture (`cards::contents`):
/// its extras, its alpha and its HUD; nothing for an item alone.
pub(super) fn tags(view: &View, id: Uuid) -> Vec<String> {
    let groups = groups(view);
    let Some(group) = groups.card_of(id).filter(|group| my_versions::own_card(view, group, id).is_none()) else {
        return Vec::new();
    };
    let hud = aurora_i18n::tr!("outfit-studio-badge-hud");
    match slot_of(group, id) {
        Some(Slot::Card) => product::tags(group, aurora_i18n::tr!("outfit-studio-badge-alpha"), hud),
        Some(Slot::Alone(at)) => group.extras.get(at).map_or_else(Vec::new, |e| {
            let alpha = (!e.drawn.is_empty()).then(|| aurora_i18n::tr!("outfit-studio-badge-alpha").to_owned());
            alpha.into_iter().chain((!e.huds.is_empty()).then(|| hud.to_owned())).collect()
        }),
        _ => Vec::new(),
    }
}

/// The name under the card `id`: the product's (`Group::title`) on its
/// card, that of an extra's own card on it, else the item's.
pub(super) fn card_name(view: &View, id: Uuid) -> String {
    let groups = groups(view);
    if let Some(name) = my_versions::card_name(view, groups.card_of(id), id) {
        return name;
    }
    let group = groups.card_of(id).and_then(|group| match slot_of(group, id)? {
        Slot::Card => Some(group),
        Slot::Alone(_) => groups.of(id).filter(|own| own.alone),
        Slot::Piece => None,
    });
    group.and_then(|group| group.title.clone()).unwrap_or_else(|| view.name(id))
}

/// How the previews name `id`: a worn piece by its own name; one not worn
/// as its card does (`card_name`), its own name after it when that is
/// another, so that "Vela Dress" also says which version its card shows.
pub(super) fn names(view: &View, id: Uuid) -> (String, Option<String>) {
    let own = view.name(id);
    if view.worn_set.contains(&id) {
        return (own, None);
    }
    let card = card_name(view, id);
    let version = (card != own).then_some(own);
    (card, version)
}

/// The card that shows `id`: its group's number and the extra whose own
/// card it is; none for an item on no card, and for a piece its card stands
/// for (an alpha, a HUD).
pub(super) fn card_of(view: &View, id: Uuid) -> Option<(usize, Option<usize>)> {
    let groups = groups(view);
    let card = groups.card(id)?;
    match slot_of(groups.all().get(card)?, id)? {
        Slot::Card => Some((card, None)),
        Slot::Alone(at) => Some((card, Some(at))),
        Slot::Piece => None,
    }
}

/// Where a listed item goes in the wardrobe.
enum Entry {
    Alone(Uuid),
    /// A card, by its group's number (`Groups::card`) and the extra whose own
    /// card it is.
    Card((usize, Option<usize>)),
    /// A version of the user's own with a card of its own beside the
    /// product's (`my_versions::own_card`), by its first piece listed.
    Mine(usize, Uuid),
}

/// The wardrobe's list (`wardrobe_items`, filtered and sorted) with one card
/// per product where its first piece listed stood, shown by the version
/// worn, else the one made for the worn body, else the first listed; an
/// extra also worn alone keeps a card of its own, and a version of the
/// user's shown as its own card follows the product's. What the card stands
/// for gets no card of its own (`Groups::hidden`), except a HUD or an alpha
/// while the HUDs or the alphas are filtered. Only the pieces the filters
/// kept count, so "Fits my body" shows the card by a version that fits.
pub(super) fn cards(view: &View, st: &State, list: Vec<Uuid>) -> Vec<Uuid> {
    let pieces_shown = matches!(st.filter.kind, Some(Kind::Place(Place::Hud | Place::Alpha)));
    folded(view, st, list, pieces_shown, st.filter.worn == Some(Wear::Never))
}

/// `list` with one card per product (`cards`), whatever the wardrobe is
/// filtered by: `pieces_shown`, what a card stands for keeps a card of its
/// own; `never_worn`, a card with a version worn or worn before is left
/// out.
pub(super) fn folded(view: &View, st: &State, list: Vec<Uuid>, pieces_shown: bool, never_worn: bool) -> Vec<Uuid> {
    let groups = groups(view);
    if groups.is_empty() {
        return list;
    }
    // what the reading found of these cards; asked on the spot without one
    let reading = st.reading.as_deref().filter(|r| Arc::ptr_eq(&r.groups, &groups));
    let ahead = reading.and_then(|r| r.ahead.as_ref()).map(|a| &a.cards);
    let role = |group: &Group, id: Uuid| ahead.map_or_else(|| product::role(group, id), |cards| cards.role(id));
    // each card's pieces, and whether each is a version
    let mut listed: HashMap<(usize, Option<usize>), Vec<(Uuid, bool)>> = HashMap::new();
    let mut order: Vec<Entry> = Vec::with_capacity(list.len());
    let mut mine: HashSet<(usize, usize)> = HashSet::new();
    for id in list {
        let Some((card, group)) = groups.card(id).and_then(|card| Some((card, groups.all().get(card)?))) else {
            order.push(Entry::Alone(id));
            continue;
        };
        let role = role(group, id);
        if let Some(v) = my_versions::own_version(view, group, role) {
            if mine.insert((card, v)) {
                order.push(Entry::Mine(card, id));
            }
            continue;
        }
        let key = match role.map(|role| product::slot(group, role)) {
            Some(Slot::Card) => (card, None),
            Some(Slot::Alone(at)) => (card, Some(at)),
            Some(Slot::Piece) if pieces_shown => {
                order.push(Entry::Alone(id));
                continue;
            }
            _ if groups.hidden(id) => continue,
            _ => {
                order.push(Entry::Alone(id));
                continue;
            }
        };
        let ids = listed.entry(key).or_default();
        if ids.is_empty() {
            order.push(Entry::Card(key));
        }
        ids.push((id, matches!(role, Some(Role::Version(_)))));
    }
    // a version on its own card stands right after its product's
    let mut beside: HashMap<usize, Vec<Uuid>> = HashMap::new();
    if !mine.is_empty() {
        order.retain(|entry| match entry {
            Entry::Mine(card, id) if listed.contains_key(&(*card, None)) => {
                beside.entry(*card).or_default().push(*id);
                false
            }
            _ => true,
        });
    }
    let body = product::body_seen(view, st);
    let made = ahead.and_then(|cards| cards.made_for(view.data, &body));
    let mut out = Vec::with_capacity(order.len());
    for entry in order {
        match entry {
            Entry::Alone(id) | Entry::Mine(_, id) => out.push(id),
            Entry::Card(key) => {
                if let Some(ids) = listed.get(&key)
                    && let Some(group) = groups.all().get(key.0)
                    && (!never_worn || !any_worn(view, group, key.1))
                    && let Some(face) = face(view, key.1.is_some(), ids, || match made.and_then(|made| made.get(key.0)) {
                        Some(made) => Cow::Borrowed(made.as_slice()),
                        None => Cow::Owned(body_versions(view, group, &body)),
                    })
                {
                    out.push(face);
                }
                if key.1.is_none()
                    && let Some(versions) = beside.remove(&key.0)
                {
                    out.extend(versions);
                }
            }
        }
    }
    out
}

/// Whether a version of a card is worn or was: the card is no longer one
/// "Not worn yet", though its other sizes and colours never were.
fn any_worn(view: &View, group: &Group, alone: Option<usize>) -> bool {
    let versions = match alone {
        Some(at) => group.extras.get(at).map_or(&[][..], |e| &e.members),
        None => &group.members,
    };
    versions.iter().any(|id| !never_worn(view.data, view.worn_set, *id))
}

/// The piece a card shows of `ids`, its pieces listed: the one worn (a
/// version first), else the version made for the worn body, else the
/// first version, else the first piece.
///
/// `ids` come with whether each is a version of the card's group; `made`
/// tells the versions made for the worn body (`body_versions`).
fn face<'a>(view: &View, alone: bool, ids: &[(Uuid, bool)], made: impl FnOnce() -> Cow<'a, [Uuid]>) -> Option<Uuid> {
    let on = |id: &Uuid| view.worn_set.contains(id);
    let mut all = ids.iter().map(|(id, _)| *id);
    if alone {
        return all.clone().find(on).or_else(|| all.next());
    }
    let mut versions = ids.iter().filter(|(_, version)| *version).map(|(id, _)| *id);
    if let Some(on) = versions.clone().find(on).or_else(|| all.clone().find(on)) {
        return Some(on);
    }
    if versions.clone().nth(1).is_some() {
        let fits = made();
        if let Some(fit) = versions.clone().find(|v| fits.contains(v)) {
            return Some(fit);
        }
    }
    versions.next().or_else(|| all.next())
}

/// The versions made for the worn body (`roles::body_versions`).
fn body_versions(view: &View, group: &Group, body: &Body) -> Vec<Uuid> {
    roles::body_versions(view.inv(), view.data, group, body)
}

/// How wearing the card of `id` begins (a click, a drop, the menu's Wear):
/// the choice to wear at once (`start` asks nothing, and it puts something
/// on), else `None` once the pick panel is open under `anchor`: a size or a
/// choice to make, a body not settled, or the card worn already, to change.
#[allow(clippy::too_many_arguments)]
fn begin(
    ctx: &egui::Context,
    view: &View,
    group: &Group,
    alone: Option<usize>,
    id: Uuid,
    anchor: Rect,
    body: &Body,
    preset: Preset,
) -> Option<Choice> {
    let card = panel_group(group, alone)?;
    if !product::worn(&card, view.worn_set) {
        let begun = start(view.inv(), view.data, &card, body);
        if !begun.asks {
            let mut choice = begun.choice;
            preset.apply(&mut choice);
            if !wear_items(&card, &choice, body).is_empty() {
                return Some(choice);
            }
        }
    }
    open_with(ctx, id, anchor, preset);
    None
}

/// Wears `choice` on the card `item` goes with as one change; an item on
/// no card, or a choice that puts nothing on, as a drop of the item alone.
fn wear_choice(view: &View, out: &mut Out, item: Uuid, choice: &Choice, body: &Body, shift: bool) {
    let groups = groups(view);
    let alone_drop = |out: &mut Out| {
        if let Some(spot) = view.spot(item) {
            act(view, out, Carried::Item(item), Some(spot), shift);
        }
    };
    let Some(group) = groups.card_of(item) else {
        alone_drop(out);
        return;
    };
    let alone = alone_of(group, item);
    let Some(card) = panel_group(group, alone) else {
        return;
    };
    let items = wear_items(&card, choice, body);
    if items.is_empty() {
        alone_drop(out);
        return;
    }
    product::wear(view, out, items, Vec::new(), title(view, group, alone, item), shift);
}

/// Wears one card as one change through the planner, as a drop does: its
/// version, extras, HUDs and alpha (`variants::wear_items` for `choice`),
/// Always add and the place locks honoured. The card is the one `item`
/// goes with; for "Wear the whole set" and the card's own clicks.
pub(super) fn wear_card(view: &View, st: &mut State, out: &mut Out, item: Uuid, choice: &model::variants::Choice) {
    let body = product::body(view, st);
    wear_choice(view, out, item, choice, &body, false);
}

/// A plain click on the wardrobe's card `id`, after the selection's: true
/// when the card is a product's, which this handles (`begin`).
pub(super) fn click(ui: &egui::Ui, view: &View, st: &mut State, out: &mut Out, id: Uuid, anchor: Rect) -> bool {
    let groups = groups(view);
    let Some(group) = groups.card_of(id) else {
        return false;
    };
    if let Some(v) = my_versions::own_card(view, group, id) {
        my_versions::wear_version(view, out, group, v, false);
        return true;
    }
    let alone = match slot_of(group, id) {
        Some(Slot::Card) => None,
        Some(Slot::Alone(at)) => Some(at),
        _ => return false,
    };
    let body = product::body(view, st);
    if let Some(choice) = begin(ui.ctx(), view, group, alone, id, anchor, &body, Preset::Plain) {
        wear_card(view, st, out, id, &choice);
    }
    true
}

/// What the card that shows `id` puts on when nobody is asked (the
/// Shuffle), the version first: the one for the worn body, in the size and
/// the colour worn most, the values of `id` where nothing says, with the
/// alpha, the HUD and the extras that go on with it. `id` alone on no card.
pub(super) fn without_asking(view: &View, id: Uuid) -> Vec<Uuid> {
    let groups = groups(view);
    let Some(group) = groups.card_of(id) else {
        return vec![id];
    };
    if let Some(v) = my_versions::own_card(view, group, id) {
        let (items, _) = my_versions::version_pieces(view, group, v);
        return if items.is_empty() { vec![id] } else { items };
    }
    let alone = match slot_of(group, id) {
        Some(Slot::Card) => None,
        Some(Slot::Alone(at)) => Some(at),
        _ => return vec![id],
    };
    let Some(card) = panel_group(group, alone) else {
        return vec![id];
    };
    let body = product::body_now(view);
    let mut choice = start(view.inv(), view.data, &card, &body).choice;
    let mut items = wear_items(&card, &choice, &body);
    let own = card.members.iter().position(|m| *m == id).and_then(|at| card.picks.get(at));
    if let Some(own) = own.filter(|_| items.is_empty()) {
        for (pick, value) in choice.picks.iter_mut().zip(own) {
            pick.get_or_insert(*value);
        }
        items = wear_items(&card, &choice, &body);
        if items.is_empty() {
            // no version has the marked values together: the one shown
            choice.picks = own.iter().copied().map(Some).collect();
            items = wear_items(&card, &choice, &body);
        }
    }
    if items.is_empty() { vec![id] } else { items }
}

/// Wears the picked cards `ids` at once ("Wear all", the selection dragged
/// onto the look): each product's card whole, as a click on it wears it,
/// the rest as they are, all as one change. A card with something to choose
/// (a size, a colour) stays off: the panel of the first opens under
/// `anchor`, and the line under the board says how to get to the next, as
/// asking again passes over the cards worn by then. False when no product's
/// card is among them or nothing is left to put on, which `act` answers.
pub(super) fn wear_cards(ctx: &egui::Context, view: &View, out: &mut Out, ids: &[Uuid], shift: bool, anchor: Rect) -> bool {
    let groups = groups(view);
    let body = product::body_now(view);
    let (mut on, mut off, mut asking) = (Vec::new(), Vec::new(), Vec::new());
    let mut whole = false;
    for id in ids {
        let Some(group) = groups.card_of(*id) else {
            on.push(*id);
            continue;
        };
        if let Some(v) = my_versions::own_card(view, group, *id) {
            let (items, replaced) = my_versions::version_pieces(view, group, v);
            on.extend(items);
            off.extend(replaced);
            whole = true;
            continue;
        }
        let alone = match slot_of(group, *id) {
            Some(Slot::Card) => None,
            Some(Slot::Alone(at)) => Some(at),
            _ => {
                on.push(*id);
                continue;
            }
        };
        let Some(card) = panel_group(group, alone) else {
            continue;
        };
        whole = true;
        if product::worn(&card, view.worn_set) {
            continue;
        }
        let begun = start(view.inv(), view.data, &card, &body);
        let items = wear_items(&card, &begun.choice, &body);
        if begun.asks || items.is_empty() {
            asking.push(*id);
        } else {
            on.extend(items);
        }
    }
    let mut seen = HashSet::new();
    on.retain(|id| seen.insert(*id));
    let new = on.iter().any(|id| !view.worn_set.contains(id));
    if !whole || (!new && asking.is_empty()) {
        return false;
    }
    if new {
        off.retain(|id| !seen.contains(id));
        let names: Vec<String> = ids
            .iter()
            .filter(|id| !asking.contains(id))
            .map(|id| card_name(view, *id))
            .collect();
        let label = listed(&names.iter().map(String::as_str).collect::<Vec<_>>());
        product::wear(view, out, on, off, label, shift);
    }
    if let Some(first) = asking.first() {
        open_for(ctx, *first, anchor);
    }
    if asking.len() > 1 {
        let more = aurora_i18n::tr!("outfit-studio-msg-more-to-choose", count = asking.len() - 1);
        out.message = Some(match out.message.take() {
            Some((said, refused)) => (format!("{said} {more}"), refused),
            None => (more, false),
        });
    }
    true
}

/// A product's card dropped from the wardrobe on its own place (`place`,
/// the place's rect `anchor`), or on another one where it belonged nowhere
/// yet, which the whole card then learns: worn as a click wears it, `shift`
/// as on any drop; the wardrobe's picked cards, let go of anywhere on the
/// look (`wear_cards`). False for anything else, which `act` drops as before.
pub(super) fn dropped(ctx: &egui::Context, view: &View, out: &mut Out, what: &Carried, place: &Spot, shift: bool, anchor: Rect) -> bool {
    let id = match what {
        Carried::Item(id) => id,
        // on the body only what the body is made of goes on (`drag::plan`)
        Carried::Items(ids) if *place != Spot::Place(Place::Body) => {
            return wear_cards(ctx, view, out, ids, shift, anchor);
        }
        _ => return false,
    };
    let id = *id;
    if view.worn_set.contains(&id) {
        return false;
    }
    let groups = groups(view);
    let Some(group) = groups.card_of(id) else {
        return false;
    };
    if let Some(v) = my_versions::own_card(view, group, id) {
        let own = view.spot(id).as_ref() == Some(place);
        if own {
            my_versions::wear_version(view, out, group, v, shift);
        }
        return own;
    }
    let alone = match slot_of(group, id) {
        Some(Slot::Card) => None,
        Some(Slot::Alone(at)) => Some(at),
        _ => return false,
    };
    // worn right away, the card already goes by what this drop taught
    let mut data = Cow::Borrowed(view.data);
    if view.spot(id).as_ref() != Some(place) {
        let learnt = drag::plan(view, what, Some(place), clash::adds(view, shift)).map(|change| Edit::learnt(&change));
        let Some(learnt) = learnt.ok().filter(|edits| !edits.is_empty()) else {
            return false;
        };
        let learnt = for_cards(view.data, &groups, learnt, |id| view.name_ref(id));
        for edit in &learnt {
            if let Some(same) = edit.item().and_then(|id| edit.for_item(id)) {
                same.apply(data.to_mut());
            }
        }
        out.edits.extend(learnt);
    }
    let view = &View { data: &data, ..*view };
    let body = product::body_now(view);
    if let Some(choice) = begin(ctx, view, group, alone, id, anchor, &body, Preset::Plain) {
        wear_choice(view, out, id, &choice, &body, shift);
    }
    true
}

/// The Wear rows of an item's menu (`menus::wear_rows`) on a product's
/// card: worn as a click wears it, `shift` for the row that adds. False
/// for an item on no card, which the row wears alone.
pub(super) fn wear_row(ctx: &egui::Context, view: &View, out: &mut Out, id: Uuid, shift: bool) -> bool {
    let groups = groups(view);
    let Some(group) = groups.card_of(id) else {
        return false;
    };
    if let Some(v) = my_versions::own_card(view, group, id) {
        my_versions::wear_version(view, out, group, v, shift);
        return true;
    }
    let alone = match slot_of(group, id) {
        Some(Slot::Card) => None,
        Some(Slot::Alone(at)) => Some(at),
        _ => return false,
    };
    let anchor = ctx
        .pointer_latest_pos()
        .map_or(Rect::NOTHING, |at| Rect::from_center_size(at, Vec2::splat(1.0)));
    let body = product::body_now(view);
    if let Some(choice) = begin(ctx, view, group, alone, id, anchor, &body, Preset::Plain) {
        wear_choice(view, out, id, &choice, &body, shift);
    }
    true
}

/// What taking `id` off takes off (`drag::plan`): the whole card for its
/// main piece, an extra with its HUDs, the item alone otherwise
/// (`model::along::take_off_list`).
pub(super) fn taken_off(view: &View, id: Uuid) -> Vec<Uuid> {
    let groups = groups(view);
    match groups.card_of(id) {
        Some(group) => model::along::take_off_list(groups.all(), group, id, view.worn_set),
        None => vec![id],
    }
}

/// A card's pick panel is open.
pub(super) fn picking(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Pick>(pick_key())).is_some()
}

/// Opens the pick panel of the card `item` goes with, under `anchor`.
pub(super) fn open_for(ctx: &egui::Context, item: Uuid, anchor: Rect) {
    open_with(ctx, item, anchor, Preset::Plain);
}

fn open_with(ctx: &egui::Context, item: Uuid, anchor: Rect, preset: Preset) {
    let pick = Pick {
        item,
        anchor,
        shown: frame_nr(ctx),
        preset,
        picked: None,
    };
    ctx.data_mut(|d| d.insert_temp(pick_key(), pick));
}

/// The pick panel, once a frame (`product::panel`): it starts on what
/// `start` marks or what the card wears, keeps its picks while open, and
/// closes on a click outside, Escape, or once it has worn something.
pub(super) fn picker(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let ctx = ui.ctx().clone();
    let key = pick_key();
    let Some(mut asked) = ctx.data(|d| d.get_temp::<Pick>(key)) else {
        return;
    };
    let now = frame_nr(&ctx);
    let groups = groups(view);
    let found = groups.card_of(asked.item).filter(|_| now <= asked.shown + 1);
    let alone = found.and_then(|group| alone_of(group, asked.item));
    let Some((group, card)) = found.and_then(|group| panel_group(group, alone).map(|card| (group, card))) else {
        ctx.data_mut(|d| d.remove::<Pick>(key));
        return;
    };
    let body = product::body(view, st);
    let mut picked = match asked.picked.take() {
        Some(picked) => picked,
        None => {
            let begun = start(view.inv(), view.data, &card, &body);
            Picked::new(view, &card, &begun, &body, asked.preset)
        }
    };
    asked.shown = now;
    let name = title(view, group, alone, asked.item);
    let mut open = true;
    let mut ask = None;
    let menu_open = egui::Popup::is_any_open(&ctx);
    // one panel per card: a click on another card opens its own rather
    // than closing this one
    egui::Popup::new(
        egui::Id::unique(("outfit_studio_card_popup", asked.item)),
        ctx.clone(),
        asked.anchor,
        ui.layer_id(),
    )
    .open_bool(&mut open)
    .align(egui::RectAlign::BOTTOM_START)
    .gap(4.0)
    .frame(egui::Frame::NONE)
    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
    .show(|ui| {
        widgets::overlay(ui, p, egui::Margin::same(10), |ui| {
            ask = product::panel(ui, p, view, st, &card, &mut picked, &body, &name, alone.is_some());
        });
    });
    // the menu of a version's pill reaches past the panel: a click in it is
    // not one outside the panel
    if menu_open {
        open = true;
    }
    if let Some(ask) = ask {
        product::act_on(view, out, groups.all(), group, &card, alone.is_some(), &picked, &body, name, ask);
        open = false;
    }
    if open {
        asked.picked = Some(picked);
        ctx.data_mut(|d| d.insert_temp(key, asked));
    } else {
        ctx.data_mut(|d| d.remove::<Pick>(key));
    }
}

/// The rows of an item's menu for its card, under the wear rows
/// (`menus::item`): choose in the panel, wear one piece only, wear without
/// the HUD or an extra that goes on by default, the product folder's own
/// choice of wearing the version for the body by itself, and "Not one
/// product" (the card split for good). Nothing for an item alone.
pub(super) fn menu_rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid, anchor: Rect) {
    let groups = groups(view);
    let Some(group) = groups.card_of(id) else {
        return;
    };
    let Some(slot) = slot_of(group, id) else {
        return;
    };
    match slot {
        Slot::Card => card_rows(ui, p, view, out, group, id, anchor),
        Slot::Alone(at) => {
            let versions = group.extras.get(at).map_or(0, |e| e.members.len());
            if versions > 1 && menu::item_detail(ui, p, ICON, aurora_i18n::tr!("outfit-studio-card-choose"), &versions.to_string()) {
                open_for(ui.ctx(), id, anchor);
            }
        }
        Slot::Piece => {}
    }
    if menu::item(ui, p, "arrows-split", aurora_i18n::tr!("outfit-studio-card-not-one")) {
        out.edits.push(Edit::Variants(Change::Ungroup(product::items_of(group))));
        out.message = Some((
            aurora_i18n::tr!("outfit-studio-card-not-one-msg", name = title(view, group, None, id)),
            false,
        ));
    }
    menu::separator(ui, p);
}

/// `menu_rows` on a product's own card.
fn card_rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, group: &Group, id: Uuid, anchor: Rect) {
    let ctx = ui.ctx().clone();
    if menu::item_detail(
        ui,
        p,
        ICON,
        aurora_i18n::tr!("outfit-studio-card-choose"),
        &group.members.len().to_string(),
    ) {
        open_for(&ctx, id, anchor);
    }
    let body = product::body_now(view);
    wear_only(ui, p, view, out, group, &body);
    let worn = product::worn(group, view.worn_set);
    if !worn
        && !group.huds.is_empty()
        && menu::item(ui, p, "circle-minus", aurora_i18n::tr!("outfit-studio-card-wear-no-hud"))
        && let Some(choice) = begin(&ctx, view, group, None, id, anchor, &body, Preset::NoHud)
    {
        wear_choice(view, out, id, &choice, &body, false);
    }
    for (at, extra) in group.extras.iter().enumerate() {
        let label = extra.label.trim();
        if worn || !extra.on || label.is_empty() {
            continue;
        }
        let row = aurora_i18n::tr!("outfit-studio-card-wear-without", name = label.to_owned());
        if menu::item(ui, p, "circle-minus", &row)
            && let Some(choice) = begin(&ctx, view, group, None, id, anchor, &body, Preset::Without(at))
        {
            wear_choice(view, out, id, &choice, &body, false);
        }
    }
    if let Some(folder) = group.folder {
        let on = auto_pick(view.data, group);
        if menu::check(ui, p, AUTO_ICON, aurora_i18n::tr!("outfit-studio-variant-auto-here"), on, true) {
            // the Studio's switch again once the folder would choose as it does
            let everywhere = !view.data.view.ask_variant;
            let choice = (!on != everywhere).then_some(!on);
            out.edits.push(Edit::Variants(Change::Folder(folder, choice)));
        }
    }
}

/// "Wear only…": every piece of the product on its own, each worn alone in
/// place of what the card wears of its kind: each version by its values
/// (the one made for the worn body marked), each extra's versions, each
/// HUD, each alpha.
fn wear_only(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, group: &Group, body: &Body) {
    let pieces = group.members.len() + group.extras.iter().map(|e| e.members.len()).sum::<usize>() + group.huds.len() + group.alphas.len();
    if pieces < 2 {
        return;
    }
    let marked = body_versions(view, group, body);
    menu::submenu(ui, p, "hand-click", aurora_i18n::tr!("outfit-studio-card-wear-only"), true, |ui| {
        let names: Vec<&str> = group.members.iter().map(|m| view.name_ref(*m)).collect();
        let short = product::distinct(&names);
        for (at, member) in group.members.iter().enumerate() {
            let label = product::describe(&group.rows, &group.picks, at).unwrap_or_else(|| short[at].clone());
            let clicked = if marked.contains(member) {
                menu::item_tag(ui, p, "shirt-filled", &label, aurora_i18n::tr!("outfit-studio-card-for-body"))
            } else {
                menu::item(ui, p, "shirt-filled", &label)
            };
            if clicked {
                let mut items = vec![*member];
                if let Some((_, with)) = group.together.iter().find(|(m, _)| m == member) {
                    items.extend(with.iter().copied());
                }
                let off: Vec<Uuid> = product::main_pieces(group)
                    .copied()
                    .filter(|id| view.worn_set.contains(id) && !items.contains(id))
                    .collect();
                product::wear(view, out, items, off, view.name(*member), false);
            }
        }
        for extra in &group.extras {
            let names: Vec<&str> = extra.members.iter().map(|m| view.name_ref(*m)).collect();
            let short = product::distinct(&names);
            for (at, member) in extra.members.iter().enumerate() {
                let value =
                    product::describe(&extra.rows, &extra.picks, at).or_else(|| (extra.members.len() > 1).then(|| short[at].clone()));
                let label = match (extra.label.trim(), value) {
                    ("", _) => names[at].to_owned(),
                    (word, Some(value)) => format!("{word} · {value}"),
                    (word, None) => word.to_owned(),
                };
                if menu::item(ui, p, "sparkles-filled", &label) {
                    let off: Vec<Uuid> = extra
                        .members
                        .iter()
                        .copied()
                        .filter(|m| m != member && view.worn_set.contains(m))
                        .collect();
                    product::wear(view, out, vec![*member], off, view.name(*member), false);
                }
            }
        }
        let names: Vec<&str> = group.huds.iter().map(|h| view.name_ref(*h)).collect();
        let short = product::distinct(&names);
        for (at, hud) in group.huds.iter().enumerate() {
            if menu::item(ui, p, cards::HUD_ICON, &short[at]) {
                product::wear(view, out, vec![*hud], Vec::new(), view.name(*hud), false);
            }
        }
        for alpha in &group.alphas {
            if menu::item(ui, p, "layers-subtract", view.name_ref(*alpha)) {
                product::wear(view, out, vec![*alpha], Vec::new(), view.name(*alpha), false);
            }
        }
    });
}

/// "Group these" on the selection's bar (`select::bar`): the picked cards,
/// every version of those that are cards of versions, become one card.
/// True when clicked, for the bar to let go of the selection. Not shown for
/// one card, nor while every version keeps a card of its own.
pub(super) fn group_button(ui: &mut egui::Ui, p: &Palette, view: &View, ids: &[Uuid], out: &mut Out, side: f32) -> bool {
    if ids.len() < 2 || view.data.view.separate_variants {
        return false;
    }
    let groups = groups(view);
    let mut members: Vec<Uuid> = Vec::new();
    for id in ids {
        let versions = groups.of(*id).map_or_else(|| vec![*id], |g| g.members.clone());
        for version in versions {
            if !members.contains(&version) {
                members.push(version);
            }
        }
    }
    let first = members.first().and_then(|id| groups.index(*id));
    let one = first.is_some() && members.iter().all(|id| groups.index(*id) == first);
    let too_many = members.len() > MAX_VERSIONS;
    let tip = if one {
        aurora_i18n::tr!("outfit-studio-variant-group-already").to_string()
    } else if too_many {
        aurora_i18n::tr!("outfit-studio-variant-group-too-many", count = MAX_VERSIONS)
    } else {
        aurora_i18n::tr!("outfit-studio-variant-group-tip").to_string()
    };
    if !widgets::icon_button_sized(ui, p, ICON, &tip, !one && !too_many, side) {
        return false;
    }
    out.message = Some((aurora_i18n::tr!("outfit-studio-variant-msg-grouped", count = members.len()), false));
    out.edits.push(Edit::Variants(Change::Group(members)));
    true
}

/// The Studio's switches for the cards of versions, last in its settings
/// menu (`settings::menu`): versions grouped at all, and a click on a card
/// of versions wearing the version for the worn body by itself (each
/// product folder can choose otherwise from its card's menu).
// called from the settings menu of the window's top bar
#[allow(dead_code)]
pub(super) fn settings(ui: &mut egui::Ui, p: &Palette, view: &View, _st: &mut State, out: &mut Out) {
    let grouped = !view.data.view.separate_variants;
    if menu::check(ui, p, ICON, aurora_i18n::tr!("outfit-studio-variant-grouping"), grouped, true) {
        out.edits.push(Edit::Variants(Change::Grouping(!grouped)));
    }
    let auto = !view.data.view.ask_variant;
    if menu::check(ui, p, AUTO_ICON, aurora_i18n::tr!("outfit-studio-variant-auto"), auto, grouped) {
        out.edits.push(Edit::Variants(Change::Auto(!auto)));
    }
}
