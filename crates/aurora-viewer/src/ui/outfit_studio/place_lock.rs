//! The lock "add, don't replace" of a place of the look (Outfit Studio,
//! Aurora's own): a button in the header of each place that holds one
//! thing at a time (hair, top, bottom, dress, shoes), beside the Shuffle's
//! lock, and of the underwear and the stockings, which hold one of each
//! kind, with the icon of Always add. While it is on, its face lit, every
//! piece dropped or clicked onto that place goes on beside what the place
//! holds, as under Always add but for that place alone, and Shift swaps
//! once. The Studio keeps it (`View::add_places`) and the planner applies
//! it (`board::adds_on`), so a drop, a click, a product card and "Wear the
//! whole set" all add there. The body has none: shape, skin and eyes
//! replace each other, one of each being worn.

use super::*;

/// The side of the lock, the Shuffle's lock's own.
const LOCK: f32 = 20.0;

/// The lock on a place's tile, left of the Shuffle's lock at the right end
/// of its header, or at that end itself on a place the Shuffle leaves be
/// (`board_layout::header_reserve` keeps the room of both).
/// Like the Shuffle's lock, it shows while it holds the place and while the
/// pointer is on the header, so an unlocked place's header stays its title
/// and count.
pub(super) fn on_tile(ui: &egui::Ui, p: &Palette, view: &View, out: &mut Out, spot: &Spot, header: Rect) {
    let Spot::Place(place) = spot else {
        return;
    };
    if !board::add_lockable(*place) {
        return;
    }
    let on = board::add_locked(view.data, *place);
    // the header with the tile's margins around it
    let near = ui.rect_contains_pointer(header.expand2(Vec2::new(8.0, 6.0)));
    if !(on || near) {
        return;
    }
    let right = if model::shuffle::lockable(*place) {
        header.right() - board_layout::HEADER_SLOT
    } else {
        header.right()
    };
    let at = Rect::from_center_size(pos2(right - LOCK / 2.0, header.center().y), Vec2::splat(LOCK));
    button(ui, p, out, *place, on, at);
}

/// The lock in the slot `at` the opened place's header makes for it
/// (`place_view`): always shown there.
pub(super) fn in_slot(ui: &egui::Ui, p: &Palette, view: &View, out: &mut Out, place: Place, at: Rect) {
    if board::add_lockable(place) {
        button(ui, p, out, place, board::add_locked(view.data, place), at);
    }
}

/// The button itself, drawn as the Shuffle's lock is: the accent while on,
/// its words saying what it does.
fn button(ui: &egui::Ui, p: &Palette, out: &mut Out, place: Place, on: bool, at: Rect) {
    let resp = ui
        .interact(at, egui::Id::unique(("outfit_studio_add_lock", place)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hot = resp.hovered();
    let (face, ink) = match (on, hot) {
        (true, true) => (p.violet_light, p.on_accent),
        (true, false) => (p.violet, p.on_accent),
        (false, true) => (p.raised, p.ink),
        (false, false) => (p.field, p.muted),
    };
    ui.painter().rect_filled(at, ui.visuals().window_corner_radius, face);
    paint_glyph(
        ui,
        clash::ADD_ICON,
        Rect::from_center_size(at.center(), Vec2::splat(LOCK * 0.7)),
        ink,
    );
    let tip = if on {
        aurora_i18n::tr!("outfit-studio-lock-add-on-tip")
    } else {
        aurora_i18n::tr!("outfit-studio-lock-add-tip")
    };
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
    if resp.on_hover_text(tip).clicked() {
        out.edits.push(Edit::AddPlace(place, !on));
    }
}
