//! A section of the side panel opened large (`side::Panel::big`), from the
//! button of its header: the alphas, the HUDs, the pieces that go together
//! or the history, over the look, with larger pictures and whole names and
//! the same switches and buttons as in the column. The tabs of its head
//! line go to the other three. The wardrobe on the left stays in use; while
//! a piece is carried, from there or from here, the large view steps aside
//! for the places of the look that can take it (`covers`). The cross,
//! Escape, or the header's button again closes it. Aurora's own, like the
//! window.

use super::*;
use egui::{Align, Layout, UiBuilder};

/// The head line, the close button on it, and its tabs.
const HEAD: f32 = 30.0;
const CLOSE: f32 = 26.0;
const TABS: f32 = 212.0;
/// A card of an alpha or a HUD: its picture on the left, the margin around
/// it, the least width that leaves its name two or three rows of a few
/// words, and the room between two cards.
const PICTURE: f32 = 72.0;
const PAD: f32 = 8.0;
const CARD: f32 = PICTURE + 2.0 * PAD;
const CARD_LEAST: f32 = 300.0;
const GAP: f32 = 8.0;
/// The button that takes a HUD off, on its card.
const EJECT: f32 = 28.0;

/// Whether the large view takes the look's room this frame; Escape closes
/// it first, on the terms of the window's other keys (`keys::active_in`),
/// before `keys::run` would also close an opened place. It gives the look
/// back while something is carried that a place could take.
pub(super) fn covers(ui: &egui::Ui, view: &View, st: &mut State) -> bool {
    if st.side.big.is_none() {
        return false;
    }
    if keys::active_in(ui.ctx(), ui.layer_id()) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        st.side.big = None;
        return false;
    }
    drag::carried(ui.ctx(), view).is_none()
}

/// The large view, in the room the look's column has left.
pub(super) fn show(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let Some(section) = st.side.big else {
        return;
    };
    side::tidy(view, st);
    let room = ui.available_rect_before_wrap();
    widgets::overlay(ui, p, egui::Margin::same(10), |ui| {
        // the overlay's margins and border around the section
        ui.set_width((room.width() - 22.0).max(120.0));
        ui.set_height((room.height() - 22.0).max(120.0));
        // what the head line's click opened shows at once
        let Some(section) = head(ui, p, view, st, out, section) else {
            return;
        };
        ui.add_space(4.0);
        match section {
            side::Section::Alphas => alphas(ui, p, view, st, out),
            side::Section::Huds => huds(ui, p, view, st, out),
            side::Section::GoesWith => {
                if !sets::large(ui, p, view, st, out) {
                    empty(ui, p, section, aurora_i18n::tr!("outfit-studio-set-empty"));
                }
            }
            side::Section::History => history::rows(ui, p, view, st, out, true),
        }
    });
}

/// The head line: the section's icon, its name and how many it holds; on
/// the right the tabs of all four, the history's Clear and the cross.
/// Returns the section to show, none once closed.
fn head(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, section: side::Section) -> Option<side::Section> {
    let counts = side::counts(view, st);
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEAD), Sense::hover());
    let mut right = ui.new_child(
        UiBuilder::new()
            .id_salt("outfit_studio_big_head")
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right.spacing_mut().item_spacing.x = 8.0;
    let back = keys::tip(ui.ctx(), aurora_i18n::tr!("outfit-studio-side-back"), keys::Command::Close);
    if widgets::icon_button_sized(&mut right, p, "x", &back, true, CLOSE) {
        st.side.big = None;
    }
    if section == side::Section::History {
        history::clear_button(&mut right, p, view, st, out);
    }
    if let Some(picked) = side::tab_row(&mut right, p, "outfit_studio_big_tabs", TABS, section, counts) {
        st.side.big = Some(picked);
    }
    let middle = row.center().y;
    widgets::paint_glyph(ui.painter(), section.icon(), pos2(row.left() + 11.0, middle), 20.0, p.violet_light);
    let font = egui::FontId::proportional(15.0);
    let count = side::Section::ALL
        .iter()
        .zip(counts)
        .find(|(s, _)| **s == section)
        .map_or(0, |(_, n)| n);
    let counted = (count > 0).then(|| ui.painter().layout_no_wrap(format!(" · {count}"), font.clone(), p.muted));
    let counted_width = counted.as_ref().map_or(0.0, |g| g.size().x);
    let left = row.left() + 30.0;
    let named = widgets::elided_galley(
        ui,
        RichText::new(section.title()).font(font).strong().color(p.ink),
        (right.min_rect().left() - 8.0 - left - counted_width).max(0.0),
    );
    let after = left + named.size().x;
    widgets::paint_row_text(ui.painter(), named, left, middle, p.ink);
    if let Some(counted) = counted {
        widgets::paint_row_text(ui.painter(), counted, after, middle, p.muted);
    }
    st.side.big
}

/// The alphas as cards, each with its switch; one switched off stays,
/// dimmed.
fn alphas(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let rows = side::alpha_list(view, st);
    if rows.is_empty() {
        empty(ui, p, side::Section::Alphas, aurora_i18n::tr!("outfit-studio-no-alphas"));
        return;
    }
    let mut flipped = None;
    cards(ui, "outfit_studio_big_alphas", rows.len(), &mut |ui, rect, index| {
        let (id, on) = rows[index];
        let control = control(rect, widgets::SWITCH_SIZE);
        face(ui, p, view, st, rect, control.left(), id, !on);
        if side::alpha_switch(ui, p, view, control, id, on) {
            flipped = Some((id, on));
        }
    });
    if let Some((id, on)) = flipped {
        side::flip(st, out, id, on);
    }
}

/// The HUDs as cards, each with where it is worn and the button that takes
/// it off; over them, all of them at once and back on.
fn huds(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let list = view.huds();
    if list.is_empty() && st.huds_off.is_empty() {
        empty(ui, p, side::Section::Huds, aurora_i18n::tr!("outfit-studio-no-huds"));
        return;
    }
    ui.horizontal(|ui| {
        if !list.is_empty() {
            side::detach_all(ui, p, view, st, out, 0.0);
        }
        side::put_back(ui, p, view, st, out, 0.0);
    });
    if list.is_empty() {
        empty(ui, p, side::Section::Huds, aurora_i18n::tr!("outfit-studio-no-huds"));
        return;
    }
    let mut detach = None;
    cards(ui, "outfit_studio_big_huds", list.len(), &mut |ui, rect, index| {
        let (id, point) = list[index];
        let control = control(rect, Vec2::splat(EJECT));
        face(ui, p, view, st, rect, control.left(), id, false);
        let mut child = ui.new_child(UiBuilder::new().max_rect(control).id_salt(("outfit_studio_big_hud", id)));
        let tip = aurora_i18n::tr!("outfit-studio-detach-hud");
        if widgets::icon_button_sized(&mut child, p, "player-eject-filled", tip, !view.busy, EJECT) {
            detach = Some((id, point));
        }
    });
    if let Some((id, point)) = detach {
        side::take_off(st, out, id, point);
    }
}

/// How many cards go in a row `width` wide, and their width: as many as
/// keep `CARD_LEAST`, one at least, the row filled from edge to edge.
fn grid(width: f32) -> (usize, f32) {
    let per_row = ((width + GAP) / (CARD_LEAST + GAP)).floor().max(1.0) as usize;
    let card = ((width - GAP * (per_row - 1) as f32) / per_row as f32).floor().max(1.0);
    (per_row, card)
}

/// Lays `count` cards out in rows that fill the width, clear of the scroll
/// bar's strip, only the rows in sight drawn (`card`, with its index).
fn cards(ui: &mut egui::Ui, salt: &str, count: usize, card: &mut dyn FnMut(&mut egui::Ui, Rect, usize)) {
    let width = widgets::scrolled_width(ui);
    let (per_row, across) = grid(width);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = GAP;
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt(salt)
            .auto_shrink([false, false])
            .show_rows(ui, CARD, count.div_ceil(per_row), |ui, rows| {
                for row in rows {
                    let (line, _) = ui.allocate_exact_size(Vec2::new(width, CARD), Sense::hover());
                    for col in 0..per_row {
                        let index = row * per_row + col;
                        if index >= count {
                            break;
                        }
                        let at = line.min + Vec2::new(col as f32 * (across + GAP), 0.0);
                        card(ui, Rect::from_min_size(at, Vec2::new(across, CARD)), index);
                    }
                }
            });
    });
}

/// The room of a card's switch or button, `size` large, at its right end.
fn control(rect: Rect, size: Vec2) -> Rect {
    Rect::from_center_size(pos2(rect.right() - PAD - 2.0 - size.x / 2.0, rect.center().y), size)
}

/// What an alpha's and a HUD's cards share: the face, the picture, then the
/// whole name and where it is worn up to `end` (`board_layout::piece_label`);
/// all of it faded while `dim` (an alpha switched off).
#[allow(clippy::too_many_arguments)]
fn face(ui: &egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, end: f32, id: Uuid, dim: bool) {
    let color = if ui.rect_contains_pointer(rect) { p.raised } else { p.field };
    ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, color);
    let pic = Rect::from_min_size(rect.min + Vec2::splat(PAD), Vec2::splat(PICTURE));
    if board_layout::paint_piece(ui, p, view, st, pic, id, &view.name(id)) {
        extra_icons::corner(ui, p, view, id, pic, false);
    }
    if dim {
        ui.painter()
            .rect_filled(pic, ui.visuals().widgets.inactive.corner_radius, p.panel.gamma_multiply(0.6));
    }
    let mut painter = ui.painter().clone();
    if dim {
        painter.multiply_opacity(0.6);
    }
    let room = Rect::from_min_max(pos2(pic.right() + 10.0, pic.top()), pos2(end - 10.0, pic.bottom()));
    board_layout::piece_label(ui, &painter, p, view, room, id);
}

/// A section that holds nothing: its icon, large and quiet, and what the
/// column says of it.
fn empty(ui: &mut egui::Ui, p: &Palette, section: side::Section, text: &str) {
    let rect = ui.available_rect_before_wrap();
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(16.0, 0.0)))
            .layout(Layout::top_down(Align::Center)),
    );
    child.add_space((rect.height() * 0.3 - 40.0).max(12.0));
    widgets::glyph(&mut child, section.icon(), p.muted_dim, 56.0);
    child.add_space(10.0);
    child.add(egui::Label::new(RichText::new(text).size(13.0).color(p.muted)).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cards_fill_the_row_and_leave_a_name_its_room() {
        // the look at the least window, as the window opens, and maximised,
        // less the large view's margins and the scroll bar's strip
        for (width, cards) in [(508.0, 1), (570.0, 1), (1010.0, 3)] {
            let (per_row, card) = grid(width);
            assert_eq!(per_row, cards, "{width}");
            assert!(card >= CARD_LEAST, "{width}: {card}");
        }
        for step in 0..300u16 {
            let width = 120.0 + f32::from(step) * 6.0;
            let (per_row, card) = grid(width);
            let used = per_row as f32 * card + (per_row - 1) as f32 * GAP;
            assert!(used <= width + 0.01, "{width}: the row runs over ({used})");
            assert!(width - used < per_row as f32 + 0.01, "{width}: the row stops short ({used})");
        }
    }

    #[test]
    fn a_card_keeps_its_name_clear_of_its_control() {
        let rect = Rect::from_min_size(pos2(20.0, 40.0), Vec2::new(CARD_LEAST, CARD));
        for size in [widgets::SWITCH_SIZE, Vec2::splat(EJECT)] {
            let control = control(rect, size);
            assert!(rect.contains_rect(control), "{control:?}");
            let name = control.left() - 10.0 - (rect.left() + PAD + PICTURE + 10.0);
            assert!(name >= 140.0, "{name}");
        }
    }

    #[test]
    fn the_head_line_has_room_for_the_longest_title_in_the_least_window() {
        // the look at 980 points, less the margins; the history's Clear
        // counted as a button of the cross's size
        let right = CLOSE + 8.0 + CLOSE + 8.0 + TABS + 8.0;
        assert!(518.0 - right - 30.0 > 150.0);
    }
}
