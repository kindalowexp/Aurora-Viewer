//! The Shuffle of the Outfit Studio (`world::outfit_studio::shuffle`): a
//! button beside Undo that puts on a new mix from the wardrobe, and a lock
//! on each place it may change. The mix is worn as one change through
//! `Request::Change`, so Undo and the history take it back like a drop.
//! The locks last as long as the session.

use super::*;
use crate::world::outfit_studio::shuffle as mix;
use std::collections::BTreeMap;

/// The side of a place's lock.
const LOCK: f32 = 20.0;

/// Where the frame keeps whether the pointer is on the Shuffle button
/// (drawn before the look): every lock shows while it is, so the button
/// says which places it would leave as they are.
fn hot_id() -> egui::Id {
    egui::Id::unique("outfit_studio_shuffle_hot")
}

/// The lock of a place the shuffle may change, at the right end of its
/// tile's header; returns the header's room left of it, for the click that
/// opens the place. It shows only while it holds the place (the accent),
/// while the pointer is on the header or on the Shuffle button, or in a
/// header no wider than itself, the slot the opened place's header makes
/// for it: an unlocked place's header stays its title and count. Shown, it
/// sits on the tile's face, so a title long enough to reach it reads up to
/// the lock instead of under it.
pub(super) fn lock(ui: &mut egui::Ui, p: &Palette, st: &mut State, spot: &Spot, header: Rect) -> Rect {
    let Spot::Place(place) = spot else {
        return header;
    };
    if !mix::lockable(*place) {
        return header;
    }
    let at = Rect::from_center_size(pos2(header.right() - LOCK / 2.0, header.center().y), Vec2::splat(LOCK));
    let room = Rect::from_min_max(header.min, pos2(at.left() - 4.0, header.max.y));
    let locked = st.locked.contains(place);
    let slot = header.width() <= LOCK + 1.0;
    // the header with the tile's margins around it
    let near = ui.rect_contains_pointer(header.expand2(Vec2::new(8.0, 6.0)));
    let shuffle_hot = ui.ctx().data(|d| d.get_temp::<bool>(hot_id())).unwrap_or(false);
    if !(locked || slot || near || shuffle_hot) {
        return room;
    }
    let resp = ui
        .interact(at, egui::Id::unique(("outfit_studio_lock", *place)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = resp.hovered();
    let (face, icon, ink) = match (locked, hot) {
        (true, true) => (p.violet_light, "lock-filled", p.on_accent),
        (true, false) => (p.violet, "lock-filled", p.on_accent),
        (false, true) => (p.raised, "lock-open", p.ink),
        (false, false) => (p.field, "lock-open", p.muted),
    };
    ui.painter().rect_filled(at, ui.visuals().window_corner_radius, face);
    paint_glyph(ui, icon, Rect::from_center_size(at.center(), Vec2::splat(LOCK * 0.7)), ink);
    let tip = if locked {
        aurora_i18n::tr!("outfit-studio-lock-on-tip")
    } else {
        aurora_i18n::tr!("outfit-studio-lock-tip")
    };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, locked, tip));
    if resp.on_hover_text(tip).clicked() {
        if locked {
            st.locked.remove(place);
        } else {
            st.locked.insert(*place);
        }
    }
    room
}

/// The Shuffle button of the top bar, greyed out while the last change is
/// still being worn; its tooltip names the places locked, and every lock
/// shows on the look while the pointer is on it.
pub(super) fn button(ui: &mut egui::Ui, p: &Palette, view: &View, st: &State, out: &mut Out) {
    ui.add_space(4.0);
    let resp = widgets::action_button_if(
        ui,
        p,
        "arrows-shuffle",
        aurora_i18n::tr!("outfit-studio-shuffle"),
        widgets::ActionKind::Flat,
        Vec2::new(110.0, 30.0),
        !view.busy,
    );
    let hot = resp.hovered();
    ui.ctx().data_mut(|d| d.insert_temp(hot_id(), hot));
    let mut tip = aurora_i18n::tr!("outfit-studio-shuffle-tip").to_string();
    if !st.locked.is_empty() {
        let places: Vec<String> = st.locked.iter().map(|place| place_label(*place)).collect();
        tip.push('\n');
        tip.push_str(&aurora_i18n::tr!("outfit-studio-shuffle-locked", places = places.join(", ")));
    }
    if resp.on_hover_text(tip).clicked() {
        shuffle(view, st, out, seed());
    }
}

/// A new seed at every click.
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64)
}

/// Plans a new mix on the places that are not locked and wears it, with the
/// line under the board saying what went on and what came off.
fn shuffle(view: &View, st: &State, out: &mut Out, seed: u64) {
    if view.busy {
        return;
    }
    let held = board::board(view.data, view.worn, view.pinned, |id| view.info(id));
    let picks = mix::picks(&candidates(view, st), &st.locked, &held, seed);
    if picks.is_empty() {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-shuffle-nothing").to_string(), false));
        return;
    }
    let label = aurora_i18n::tr!("outfit-studio-shuffle").to_string();
    let (swaps, beside) = whole(view, picks);
    match view.worn_board().swap_places(&swaps) {
        Ok(mut change) => {
            let on: Vec<String> = change.wear.iter().map(|id| variants::card_name(view, *id)).collect();
            change.wear.extend(beside.iter().filter(|id| !view.worn_set.contains(id)));
            change.remove.retain(|id| !beside.contains(id));
            let asked: Vec<Uuid> = swaps.iter().map(|(_, id)| *id).chain(beside).collect();
            along::complete(view, &mut change, &asked);
            let mut parts = vec![aurora_i18n::tr!("outfit-studio-msg-shuffled", names = on.join(", "))];
            if !change.remove.is_empty() {
                parts.push(along::off_text(view, &change));
            }
            parts.push(aurora_i18n::tr!("outfit-studio-msg-rest").to_string());
            out.edits.extend(along::put_on(view, &change, &asked));
            if let Some(action) = studio_inv::board_action(&change) {
                out.requests.push(Request::Change { action, label });
            }
            out.message = Some((parts.join(" "), false));
        }
        Err(refusal) => out.message = Some((refusal_text(&label, refusal), true)),
    }
}

/// The picks as their cards wear them (`variants::without_asking`): the
/// piece that takes each place, a product's version for the worn body among
/// them, and what goes on beside it (its alpha, its HUD, its extras).
/// Another piece of clothing of a set stays off, as its place has a pick
/// or a lock of its own.
fn whole(view: &View, picks: Vec<(Place, Uuid)>) -> (Vec<(Place, Uuid)>, Vec<Uuid>) {
    let mut beside = Vec::new();
    let swaps = picks
        .into_iter()
        .map(|(place, id)| {
            let pieces = variants::without_asking(view, id);
            let takes = |piece: &Uuid| !view.worn_set.contains(piece) && view.spot(*piece) == Some(Spot::Place(place));
            let Some(main) = pieces.iter().copied().find(takes) else {
                return (place, id);
            };
            let clothing = |piece: Uuid| matches!(view.spot(piece), Some(Spot::Place(on)) if mix::lockable(on));
            beside.extend(pieces.into_iter().filter(|piece| *piece != main && !clothing(*piece)));
            (place, main)
        })
        .collect();
    (swaps, beside)
}

/// What each place may take: the wardrobe's own list (`wardrobe_items`) by
/// its cards (`variants::cards`, a product once, whatever its versions),
/// narrowed like the wardrobe while its Favorites or a category pill is on
/// (so a shuffle can stay within "Party"), the search left out; only what
/// is not worn, never a body part nor a box still to unpack
/// (`model::unpack::Index::any_box`), and only what shows on a place the shuffle
/// changes, not on a category's own place.
fn candidates(view: &View, st: &State) -> BTreeMap<Place, Vec<Uuid>> {
    let scope = State {
        filter: st.filter.for_shuffle(),
        reading: st.reading.clone(),
        ..Default::default()
    };
    let inv = view.inv();
    let boxes = view.boxes();
    let mut out: BTreeMap<Place, Vec<Uuid>> = BTreeMap::new();
    let list = wardrobe_items(inv, view.data, &scope, view.worn_set, view.points);
    for id in variants::cards(view, &scope, list) {
        if view.worn_set.contains(&id) || inv.items.get(&id).is_some_and(|it| boxes.any_box(view.data, it)) {
            continue;
        }
        // a demo the wardrobe hides is no candidate either
        if view.data.view.hide_demos && super::demos::is_demo(view, id) {
            continue;
        }
        let Some(it) = view.info(id) else {
            continue;
        };
        let point = view.points.get(&id).copied();
        if it.is_bodypart() || board::own_place(view.data, &it, point).is_some() {
            continue;
        }
        let (place, _) = board::place_of(view.data, &it, point);
        if mix::lockable(place) {
            out.entry(place).or_default().push(id);
        }
    }
    out
}
