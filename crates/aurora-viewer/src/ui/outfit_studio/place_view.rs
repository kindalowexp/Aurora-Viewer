//! A place of the look opened over the whole board (`State::open_place`),
//! from its header or its "+N": every piece it holds as a large card with
//! its picture, its whole name and where it is worn (the attachment point,
//! or the kind of clothing or body part), taken off by its cross or Delete,
//! dragged onto another place or back to the wardrobe, its menu on the
//! right button, like a picture on the board. The header goes back to all
//! the places, takes every piece off at once when all of them can come off,
//! and orders the cards by name or as they were put on. The whole view
//! stays a drop target for the place. Aurora's own, like the window.

use super::*;

/// The least and largest side of a card's picture: the cards fill the
/// width, as many to a row as keeps every picture within these.
const PICTURE_MIN: f32 = 120.0;
const PICTURE_MAX: f32 = 200.0;
/// The margin around the picture inside its card.
const PAD: f32 = 6.0;
/// Between two cards, across and down.
const GAP: f32 = 10.0;
const NAME_SIZE: f32 = 12.5;
const KIND_SIZE: f32 = 11.0;
/// The take-off cross over a card's picture.
const CROSS: f32 = 22.0;

/// The opened place `spot` with its worn `items`, in the order the board
/// gives them (the Current Outfit's).
pub(super) fn show(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, spot: &Spot, items: &[Uuid]) {
    let area = ui.available_rect_before_wrap();
    header(ui, p, view, st, out, spot, items);
    ui.add_space(8.0);
    if items.is_empty() {
        empty(ui, p, spot);
    } else {
        let names: Vec<(Uuid, String)> = items.iter().map(|id| (*id, view.name(*id))).collect();
        let order = ordered(&names, st.open_place_by_name);
        cards(ui, p, view, st, out, spot, &order);
    }
    drop_target(ui, p, view, out, area, Some(spot.clone()));
}

/// Back to all the places, the place's icon, name and count; on the right
/// the Shuffle's lock of the place and its lock to add (as on its tile),
/// the order of the cards, and "Take all off" while every piece can come
/// off.
fn header(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, spot: &Spot, items: &[Uuid]) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        let back = keys::tip(ui.ctx(), aurora_i18n::tr!("outfit-studio-all-places"), keys::Command::Close);
        if widgets::icon_button(ui, p, "arrow-left", &back, true) {
            st.open_place = None;
        }
        ui.add_space(2.0);
        widgets::glyph(ui, spot_icon(spot), p.violet_light, 18.0);
        // the actions keep their room on the right; a long category name is cut
        let width = (ui.available_width() - 260.0).max(60.0);
        ui.add(widgets::elided_label(
            ui,
            RichText::new(view.spot_label(spot)).size(14.0).strong().color(p.ink),
            width,
        ));
        if !items.is_empty() {
            ui.label(RichText::new(format!("· {}", items.len())).size(14.0).color(p.muted));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Spot::Place(place) = spot
                && model::shuffle::lockable(*place)
            {
                let (at, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                shuffle::lock(ui, p, st, spot, at);
            }
            if let Spot::Place(place) = spot
                && board::add_lockable(*place)
            {
                let (at, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                place_lock::in_slot(ui, p, view, out, *place, at);
            }
            if items.len() > 1 {
                let tip = if st.open_place_by_name {
                    aurora_i18n::tr!("outfit-studio-place-by-name")
                } else {
                    aurora_i18n::tr!("outfit-studio-place-worn-order")
                };
                widgets::sort_by_name_toggle(ui, p, &mut st.open_place_by_name, tip);
            }
            if widgets::icon_button_sized(
                ui,
                p,
                "hanger-2-filled",
                aurora_i18n::tr!("outfit-studio-find-for-place"),
                true,
                24.0,
            ) {
                let kind = match spot {
                    Spot::Place(place) => super::filter::Kind::Place(*place),
                    Spot::Own(id) => super::filter::Kind::Category(id.clone()),
                };
                filters::show_place(st, Some(kind));
            }
            if all_come_off(view, items)
                && widgets::action_button_if(
                    ui,
                    p,
                    "circle-x-filled",
                    aurora_i18n::tr!("outfit-studio-take-all-off"),
                    widgets::ActionKind::Flat,
                    Vec2::new(0.0, 24.0),
                    !view.busy,
                )
                .on_hover_text(aurora_i18n::tr!("outfit-studio-take-all-off-tip"))
                .clicked()
            {
                take_all_off(view, out, items);
            }
        });
    });
}

/// Every piece of the place can come off: none is a body part (an avatar
/// always wears one of each) nor pinned (the viewer's bridge), as
/// `Worn::take_off` reads them.
fn all_come_off(view: &View, items: &[Uuid]) -> bool {
    !items.is_empty()
        && items
            .iter()
            .all(|id| !view.pinned.contains(id) && view.info(*id).is_some_and(|it| !it.is_bodypart()))
}

/// Takes the place's pieces off as one change kept in the history, each
/// with the alpha and the HUD of its card, like a piece's cross
/// (`variants::taken_off`), so Undo puts them all back at once. Greyed out
/// while the last change is on its way, as a queued drop would wear them.
fn take_all_off(view: &View, out: &mut Out, items: &[Uuid]) {
    let mut off: Vec<Uuid> = Vec::new();
    for id in items.iter().flat_map(|id| variants::taken_off(view, *id)) {
        if !off.contains(&id) {
            off.push(id);
        }
    }
    let change = view.worn_board().take_off(&off);
    if change.remove.is_empty() {
        return;
    }
    let label = view.names(&change.remove);
    let text = change_text(view, &change, &label, true);
    if let Some(action) = studio_inv::board_action(&change) {
        out.requests.push(Request::Change { action, label });
    }
    out.message = Some((text, false));
}

/// The pieces by name (natural order, case folded), or as they come.
fn ordered(names: &[(Uuid, String)], by_name: bool) -> Vec<Uuid> {
    let mut list: Vec<&(Uuid, String)> = names.iter().collect();
    if by_name {
        list.sort_by_cached_key(|(_, name)| crate::natural_order::key(name));
    }
    list.into_iter().map(|(id, _)| *id).collect()
}

/// How many cards go in a row `width` wide, and their width: the fewest
/// that keep every picture at most `PICTURE_MAX`, never so many that one
/// gets under `PICTURE_MIN`; one card alone is never wider than the
/// largest.
fn columns(width: f32) -> (usize, f32) {
    let (least, most) = (PICTURE_MIN + 2.0 * PAD, PICTURE_MAX + 2.0 * PAD);
    let fit = ((width + GAP) / (least + GAP)).floor().max(1.0) as usize;
    let wanted = ((width + GAP) / (most + GAP)).ceil().max(1.0) as usize;
    let cols = wanted.min(fit);
    let card = ((width - GAP * (cols as f32 - 1.0)) / cols as f32).floor();
    (cols, card.clamp(2.0 * PAD + 1.0, most))
}

/// The cards in rows that fill the width, only the rows in sight drawn;
/// the rows keep clear of the scroll bar's strip, so the last card of a
/// row is never under it.
fn cards(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, spot: &Spot, items: &[Uuid]) {
    let width = widgets::scrolled_width(ui);
    let (cols, card) = columns(width);
    let (name_row, kind_row) = ui.fonts_mut(|f| {
        (
            f.row_height(&egui::FontId::proportional(NAME_SIZE)),
            f.row_height(&egui::FontId::proportional(KIND_SIZE)),
        )
    });
    // the picture (it ends a margin short of the card's width), two lines
    // of the name, the line of where it is worn, the margin under it
    let height = ((card - PAD) + 4.0 + 2.0 * name_row + 2.0 + kind_row + PAD).ceil();
    let rows = items.len().div_ceil(cols);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt(("outfit_studio_open_place", spot))
            .auto_shrink([false, false])
            .show_rows(ui, height, rows, |ui, range| {
                for row in range {
                    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
                    for col in 0..cols {
                        let Some(id) = items.get(row * cols + col) else {
                            break;
                        };
                        let rect = Rect::from_min_size(row_rect.min + Vec2::new(col as f32 * (card + GAP), 0.0), Vec2::new(card, height));
                        piece(ui, p, view, st, out, rect, *id);
                    }
                }
            });
    });
}

/// One worn piece: its picture (or the placeholder of a piece without
/// one) with the badges of the wardrobe's cards (`cards::badges`: HUD,
/// favourite…), its name on two lines broken between words only, where it
/// is worn in a muted line; the cross that takes it off under the pointer.
/// Dragged, it leaves the board like a picture of a tile (`board_thumb`).
fn piece(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, id: Uuid) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_open_piece", id)), Sense::click_and_drag());
    let hovered = resp.hovered();
    if hovered {
        st.goes_with.hover(id);
    }
    let info = view.info(id);
    let removable = info.as_ref().is_some_and(|it| !it.is_bodypart()) && !view.pinned.contains(&id);
    if removable && resp.contains_pointer() {
        st.hovered_thumb = Some(id);
    }
    let painter = ui.painter_at(rect.expand(1.0));
    let radius = ui.visuals().window_corner_radius;
    painter.rect_filled(rect, radius, if hovered { p.raised } else { p.field });
    if hovered && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        // as on the wardrobe's cards
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }
    let side = rect.width() - 2.0 * PAD;
    let pic = Rect::from_min_size(rect.min + Vec2::splat(PAD), Vec2::splat(side));
    let name = view.name(id);
    if board_layout::paint_piece(ui, p, view, st, pic, id, &name) {
        extra_icons::corner(ui, p, view, id, pic, false);
    }
    cards::badges(ui, p, view, id, pic);
    board_layout::paint_words(
        &painter,
        pos2(pic.left(), pic.bottom() + 4.0),
        &name,
        &egui::FontId::proportional(NAME_SIZE),
        p.ink,
        side,
        2,
    );
    let kind = info.as_ref().map(|it| worn_as(view, it)).unwrap_or_default();
    if !kind.is_empty() {
        // on the card's last line, level with its neighbours' whatever the
        // length of the names above
        let mut job = egui::text::LayoutJob::simple(kind, egui::FontId::proportional(KIND_SIZE), p.muted, side);
        job.wrap.max_rows = 1;
        job.wrap.overflow_character = Some('…');
        let galley = painter.layout_job(job);
        let top = rect.bottom() - PAD - galley.size().y;
        painter.galley(pos2(pic.left(), top), galley, p.muted);
    }
    if removable && hovered {
        let cross = Rect::from_center_size(pos2(pic.right() - 13.0, pic.top() + 13.0), Vec2::splat(CROSS));
        let x = ui.interact(cross, egui::Id::unique(("outfit_studio_open_off", id)), Sense::click());
        // a light danger face takes the navy mark (docs/BRANDING.md)
        let (face, mark) = if x.hovered() { (p.danger, p.navy) } else { (p.panel, p.ink) };
        painter.circle_filled(cross.center(), CROSS / 2.0, face);
        paint_glyph(ui, "x", cross.shrink(5.0), mark);
        let off = keys::tip(ui.ctx(), aurora_i18n::tr!("outfit-studio-take-off"), keys::Command::TakeOff);
        if x.on_hover_text(off).clicked() {
            act(view, out, Carried::Item(id), None, false);
        }
    }
    let hint = if removable {
        aurora_i18n::tr!("outfit-studio-preview-board-tip")
    } else {
        ""
    };
    let resp = preview::item_tooltip(resp, p, view, st, id, hint);
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Item(id),
                from_board: true,
            },
        );
    }
    item_menu(&resp, p, view, st, out, id);
}

/// Where a worn piece is: the attachment point an object is on (else the
/// one it was saved with), or the kind of a clothing layer or body part;
/// nothing for an object on no known point. The names beside the pictures
/// of a place say it too (`board_layout::piece_label`).
pub(super) fn worn_as(view: &View, it: &ItemInfo) -> String {
    if it.is_attachment() {
        let point = view
            .points
            .get(&it.id)
            .copied()
            .filter(|point| *point != 0)
            .or(it.saved_point())
            .unwrap_or(0);
        return point_label(view.world, point);
    }
    it.wearable_type()
        .and_then(|kind| appearance::wearables().get(usize::from(kind)))
        .map(|name| name.to_string())
        .unwrap_or_default()
}

/// Nothing worn on the place: its icon, large and quiet, and how to fill it.
fn empty(ui: &mut egui::Ui, p: &Palette, spot: &Spot) {
    let rect = ui.available_rect_before_wrap();
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(16.0, 0.0)))
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    child.add_space((rect.height() * 0.3 - 40.0).max(12.0));
    widgets::glyph(&mut child, spot_icon(spot), p.muted_dim, 56.0);
    child.add_space(10.0);
    child.label(
        RichText::new(aurora_i18n::tr!("outfit-studio-place-empty"))
            .size(14.0)
            .strong()
            .color(p.ink),
    );
    child.add(
        egui::Label::new(
            RichText::new(aurora_i18n::tr!("outfit-studio-place-empty-hint"))
                .size(12.0)
                .color(p.muted),
        )
        .wrap(),
    );
    ui.allocate_rect(rect, Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_fill_the_row_with_pictures_between_the_least_and_the_largest() {
        // every width from one card at its least up, past a maximised window
        for step in 0..330u16 {
            let width = PICTURE_MIN + 2.0 * PAD + f32::from(step) * 7.0;
            let (cols, card) = columns(width);
            assert!(cols >= 1, "{width}");
            let picture = card - 2.0 * PAD;
            assert!((PICTURE_MIN..=PICTURE_MAX).contains(&picture), "{width}: {cols} × {picture}");
            let used = cols as f32 * card + (cols as f32 - 1.0) * GAP;
            assert!(used <= width + 0.01, "{width}: the row runs over ({used})");
            // as few columns as that allows: one fewer would make the
            // pictures larger than the largest
            if cols > 1 {
                let fewer = (width - GAP * (cols as f32 - 2.0)) / (cols - 1) as f32;
                assert!(fewer > PICTURE_MAX + 2.0 * PAD, "{width}: {} columns would do", cols - 1);
            }
        }
    }

    #[test]
    fn the_window_sizes_give_large_pictures() {
        // the look at the window's opening size, maximised, and at its least
        for (width, cols) in [(560.0, 3), (1300.0, 6), (370.0, 2)] {
            let (got, card) = columns(width);
            assert_eq!(got, cols, "{width}");
            assert!(card - 2.0 * PAD >= 160.0, "{width}: {card}");
        }
        // narrower than one card at its least: one card, the whole width
        let (cols, card) = columns(100.0);
        assert_eq!(cols, 1);
        assert!((card - 100.0).abs() < 0.5, "{card}");
    }

    #[test]
    fn the_pieces_go_by_name_or_as_they_were_put_on() {
        let a = Uuid::from_u128(1);
        let b = Uuid::from_u128(2);
        let c = Uuid::from_u128(3);
        let names = vec![(a, "ring 10".to_string()), (b, "Bracelet".to_string()), (c, "Ring 2".to_string())];
        assert_eq!(ordered(&names, false), vec![a, b, c]);
        assert_eq!(ordered(&names, true), vec![b, c, a]);
    }
}
