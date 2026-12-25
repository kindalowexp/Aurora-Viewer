//! The Body (base) place of the look, drawn by its own tile (`tile` hands
//! it over): what the avatar is made of rather than a row of pieces. The
//! mesh head and the mesh body as the two big pictures, their makers under
//! them; the system body parts (shape, skin, eyes, hair base) as labelled
//! chips; whatever else the base holds (tattoo and universal layers,
//! hands, feet…) as chips too while they are few (`REST_SHOWN`), else as
//! one "+N more" that opens the place
//! (`world::outfit_studio::base` sorts them). The pictures behave as on
//! every place (`board_thumb`); a body part is only ever replaced, never
//! taken off, so its chip has no cross. A base without any attachment (a
//! system avatar) has no picture to show: its chips fill the tile.

use super::*;
use crate::world::outfit_studio::base::{self as body_base, Base};

const GAP: f32 = 6.0;
const ROW_GAP: f32 = 4.0;
/// The least and the most height of a chip: chips share the room they are
/// given between the two.
const CHIP_MIN_H: f32 = 22.0;
const CHIP_MAX_H: f32 = 30.0;
/// The least width of a chip: its icon and a dozen letters of the name.
const CHIP_MIN_W: f32 = 110.0;
/// The rows of chips under the pictures a tall place keeps room for
/// (`tallest`).
const CHIP_ROWS: f32 = 3.0;
/// A chip this wide also writes its kind at its right end.
const KIND_WIDTH: f32 = 170.0;
/// The least side of the pictures; below it the tile shows one row of
/// squares.
const PICTURE_MIN: f32 = 36.0;
/// From this side on a picture carries its maker and kind under it, from
/// `NAMED` on its name too.
const CAPTION_FROM: f32 = 56.0;
const NAMED: f32 = 140.0;
/// One line under a picture, and the room between the picture and it.
const CAPTION_LINE: f32 = 14.0;
const CAPTION_GAP: f32 = 2.0;
/// The chips the pictures leave room for at the least: shape, skin, eyes
/// and the "+N more". The hair base, hidden under a mesh hair, is the
/// first to go behind the "+N more" when the pictures can grow for it.
const ESSENTIAL: usize = 4;
/// Up to this many pieces beyond the body parts have chips of their own:
/// "+1 more" would take the room of the piece it stands for, and say less.
const REST_SHOWN: usize = 3;

/// The whole Body (base) tile, as `tile` draws the other places: its
/// header (icon, name and count, a click opens the place) with the room at
/// its right end kept for the picker of base outfits
/// (`bases::picker_button`, which the opening click leaves free), its
/// content, and a drop target for the place.
pub(super) fn tile(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, items: &[Uuid]) {
    let spot = Spot::Place(Place::Body);
    let painter = ui.painter_at(rect.expand(2.0));
    painter.rect_filled(rect, ui.visuals().window_corner_radius, p.field);
    let label = place_label(Place::Body);
    // the button of base outfits, right of the name, laid first so the name
    // is cut before it and the click that opens the place stops short of it
    // (`bases`); with nothing to show it keeps the header's usual room
    let row = Rect::from_min_size(rect.min + Vec2::new(8.0, 6.0), Vec2::new((rect.width() - 16.0).max(0.0), 18.0));
    let named = painter
        .layout_no_wrap(format!("{label} · {}", items.len()), widgets::control_font(ui, 13.0), p.ink)
        .size()
        .x;
    let slot_left = (row.left() + 22.0 + named + 8.0)
        .min(row.right() - board_layout::HEADER_SLOT)
        .max(row.left());
    let mut picker = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("outfit_studio_bases_picker")
            .max_rect(Rect::from_min_max(pos2(slot_left, row.top()), row.max))
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    bases::picker_button(&mut picker, p, view, st, out);
    let reserve = (row.right() - picker.min_rect().left() + 4.0).max(board_layout::HEADER_SLOT);
    let (header, cut) = board_layout::tile_header(ui, &painter, p, rect, place_icon(Place::Body), &label, items.len(), reserve);
    let area = Rect::from_min_max(pos2(rect.left() + 8.0, header.bottom() + 6.0), rect.max - Vec2::splat(8.0));
    filters::from_place(ui, p, st, &spot, area, rect);
    if items.is_empty() {
        board_layout::empty_place(
            ui,
            &painter,
            p,
            area,
            place_icon(Place::Body),
            &board_layout::empty_hint(view, &spot),
        );
    } else if area.width() >= 16.0 && area.height() >= 16.0 {
        let base = body_base::base(view.data, items, |id| view.info(id), |id| view.points.get(&id).copied());
        contents(ui, p, view, st, out, area, items.len(), &base);
    }
    let header = shuffle::lock(ui, p, st, &spot, header);
    board_layout::opener(ui, st, &spot, header, reserve, &label, cut, items.len());
    drop_target(ui, p, view, out, rect, Some(spot));
}

/// How the content of the tile is laid out in its area.
#[derive(Debug, PartialEq)]
enum Plan {
    /// The head's and the body's pictures side by side, `captions` lines
    /// under each, and the chips that fit: beside the pictures first, then
    /// in rows under them.
    Pictures {
        pictures: [Rect; 2],
        captions: usize,
        chips: Vec<Rect>,
    },
    /// No attachment in the base: the chips alone.
    Chips(Vec<Rect>),
    /// Too small for the chips: one row of squares, the pictures, the body
    /// parts that fit (`part_square`) and a "+N".
    Row { side: f32 },
}

/// The lines of caption under a picture of `side`.
fn caption_lines(side: f32) -> usize {
    if side < CAPTION_FROM {
        0
    } else if side < NAMED {
        1
    } else {
        2
    }
}

fn caption_height(lines: usize) -> f32 {
    if lines == 0 {
        0.0
    } else {
        CAPTION_GAP + lines as f32 * CAPTION_LINE
    }
}

/// The height of an area `width` wide past which the pictures, their
/// captions and the chips under them grow no more.
pub(super) fn tallest(width: f32) -> f32 {
    let side = ((width - GAP) / 2.0).max(0.0);
    side + caption_height(2) + GAP + CHIP_ROWS * (CHIP_MAX_H + ROW_GAP)
}

/// How many chips `room` holds at their least size.
fn capacity(room: Rect) -> usize {
    if room.width() < CHIP_MIN_W || room.height() < CHIP_MIN_H {
        return 0;
    }
    let cols = ((room.width() + GAP) / (CHIP_MIN_W + GAP)).floor() as usize;
    let rows = ((room.height() + ROW_GAP) / (CHIP_MIN_H + ROW_GAP)).floor() as usize;
    cols * rows
}

/// The room beside two pictures of `side` set at the top left of `area`
/// (as tall as they are with their captions), and the room under them.
fn rooms(area: Rect, side: f32) -> (Rect, Rect) {
    let block = side + caption_height(caption_lines(side));
    let beside = Rect::from_min_max(
        pos2(area.left() + 2.0 * side + 2.0 * GAP, area.top()),
        pos2(area.right(), area.top() + block),
    );
    let under = Rect::from_min_max(pos2(area.left(), area.top() + block + GAP), area.max);
    (beside, under)
}

/// Lays `wanted` chips (the body parts and the "+N more") out with the two
/// pictures in `area`: the pictures as large as leaves room for the
/// essential chips (`ESSENTIAL`), else as large as leaves room for one; a
/// row of squares when not even that fits, or when it shows more of them (a
/// low, wide tile: one chip beside the pictures is the "+N more" alone).
/// `mesh` false: no pictures.
fn plan(area: Rect, wanted: usize, mesh: bool) -> Plan {
    if !mesh {
        return Plan::Chips(chip_rects(area, wanted));
    }
    let (w, h) = (area.width(), area.height());
    let must = wanted.min(ESSENTIAL);
    let mut fallback = None;
    let mut side = h.min((w - GAP) / 2.0).floor();
    while side >= PICTURE_MIN {
        if side + caption_height(caption_lines(side)) <= h {
            let (beside, under) = rooms(area, side);
            let room = capacity(beside) + capacity(under);
            if room >= must {
                return pictures_at(area, side, wanted);
            }
            if room > 0 && fallback.is_none() {
                fallback = Some(side);
            }
        }
        side -= 1.0;
    }
    let square = h.min((w - 2.0 * GAP) / 3.0).floor().max(16.0);
    if let Some(side) = fallback {
        let (beside, under) = rooms(area, side);
        let chips = wanted.min(capacity(beside) + capacity(under));
        if wanted.min(squares(w, square).saturating_sub(2)) <= chips {
            return pictures_at(area, side, wanted);
        }
    }
    Plan::Row { side: square }
}

/// How many squares of `side` a row `width` wide holds.
fn squares(width: f32, side: f32) -> usize {
    ((width + GAP) / (side + GAP)).floor() as usize
}

/// The pictures at `side` and as many of `wanted` chips as fit around
/// them; the pictures in the middle of the width when no chip stands
/// beside them, the whole in the middle of the height.
fn pictures_at(area: Rect, side: f32, wanted: usize) -> Plan {
    let captions = caption_lines(side);
    let block = side + caption_height(captions);
    let (beside, under) = rooms(area, side);
    let next_to = wanted.min(capacity(beside));
    let below = (wanted - next_to).min(capacity(under));
    let mut chips = chip_rects(beside, next_to);
    let under_chips = chip_rects(under, below);
    let height = under_chips.last().map_or(block, |last| last.bottom() - area.top());
    chips.extend(under_chips);
    let dx = if next_to == 0 {
        ((area.width() - 2.0 * side - GAP) / 2.0).floor().max(0.0)
    } else {
        0.0
    };
    let dy = ((area.height() - height) / 2.0).floor().max(0.0);
    Plan::Pictures {
        pictures: [
            Rect::from_min_size(area.min + Vec2::new(dx, dy), Vec2::splat(side)),
            Rect::from_min_size(area.min + Vec2::new(dx + side + GAP, dy), Vec2::splat(side)),
        ],
        captions,
        chips: chips.into_iter().map(|c| c.translate(Vec2::new(0.0, dy))).collect(),
    }
}

/// As many of `wanted` chips as `room` holds, in the fewest columns that
/// hold them all (a long name reads whole), each row as tall as the room
/// allows between the chips' bounds; a last chip alone on its row takes
/// the whole row.
fn chip_rects(room: Rect, wanted: usize) -> Vec<Rect> {
    if wanted == 0 || room.width() < 1.0 {
        return Vec::new();
    }
    let fit_rows = ((room.height() + ROW_GAP) / (CHIP_MIN_H + ROW_GAP)).floor().max(0.0) as usize;
    if fit_rows == 0 {
        return Vec::new();
    }
    let max_cols = (((room.width() + GAP) / (CHIP_MIN_W + GAP)).floor() as usize).clamp(1, wanted);
    let cols = (1..=max_cols).find(|c| fit_rows * c >= wanted).unwrap_or(max_cols);
    let count = wanted.min(fit_rows * cols);
    let rows = count.div_ceil(cols);
    let h = ((room.height() - (rows - 1) as f32 * ROW_GAP) / rows as f32)
        .clamp(CHIP_MIN_H, CHIP_MAX_H)
        .floor();
    let w = ((room.width() - (cols - 1) as f32 * GAP) / cols as f32).floor();
    (0..count)
        .map(|i| {
            let (row, col) = (i / cols, i % cols);
            let alone = i + 1 == count && col == 0 && cols > 1;
            Rect::from_min_size(
                room.min + Vec2::new(col as f32 * (w + GAP), row as f32 * (h + ROW_GAP)),
                Vec2::new(if alone { room.width() } else { w }, h),
            )
        })
        .collect()
}

/// The pictures, the chips and the "+N more" of the base in `area`;
/// `total`, the pieces the place holds.
#[allow(clippy::too_many_arguments)]
fn contents(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, area: Rect, total: usize, base: &Base) {
    let (chips, rest) = chips_of(base);
    let wanted = chips.len() + usize::from(!rest.is_empty());
    let parts = chips;
    match plan(area, wanted, base.mesh) {
        Plan::Pictures { pictures, captions, chips } => {
            picture(ui, p, view, st, out, pictures[0], base.head, true, captions);
            picture(ui, p, view, st, out, pictures[1], base.body, false, captions);
            chips_and_more(ui, p, view, st, out, &chips, &parts, rest, total);
        }
        Plan::Chips(chips) => chips_and_more(ui, p, view, st, out, &chips, &parts, rest, total),
        Plan::Row { side } => {
            let mut rects = (0..squares(area.width(), side))
                .map(|i| Rect::from_min_size(area.min + Vec2::new(i as f32 * (side + GAP), 0.0), Vec2::splat(side)))
                .collect::<Vec<_>>()
                .into_iter();
            for id in [base.head, base.body].into_iter().flatten() {
                let Some(rect) = rects.next() else {
                    return;
                };
                board_thumb_band(ui, p, view, st, out, rect, id, true);
            }
            let shown = shown_parts(rects.len(), parts.len(), wanted);
            for ((kind, id), rect) in parts.iter().zip(rects.by_ref()).take(shown) {
                match kind {
                    Some(kind) => part_square(ui, p, view, st, out, rect, *kind, *id),
                    None => board_thumb_band(ui, p, view, st, out, rect, *id, true),
                }
            }
            let hidden = hidden_pieces(&parts[shown..], rest);
            if let Some(rect) = rects.next()
                && !hidden.is_empty()
            {
                more(ui, p, view, st, rect, &hidden, total, true);
            }
        }
    }
}

/// A piece of the base with a chip of its own: a body part with its
/// wearable type, or one of the few further pieces.
type Chip = (Option<u8>, Uuid);

/// The pieces with a chip of their own, and those behind the "+N more".
fn chips_of(base: &Base) -> (Vec<Chip>, &[Uuid]) {
    let mut chips: Vec<Chip> = base.parts().into_iter().map(|(kind, id)| (Some(kind), id)).collect();
    if base.rest.len() > REST_SHOWN {
        return (chips, &base.rest);
    }
    chips.extend(base.rest.iter().map(|id| (None, *id)));
    (chips, &[])
}

/// How many of `parts` chips show in `room` places that hold `wanted`
/// things, the "+N more" among them: when not all fit, the last place says
/// how many more.
fn shown_parts(room: usize, parts: usize, wanted: usize) -> usize {
    if room >= wanted { parts } else { room.saturating_sub(1) }
}

/// What the "+N more" stands for: the parts left out, then the rest.
fn hidden_pieces(parts: &[Chip], rest: &[Uuid]) -> Vec<Uuid> {
    parts.iter().map(|(_, id)| *id).chain(rest.iter().copied()).collect()
}

/// The pieces' chips in `rects`, in order, and the "+N more" in the room
/// after them (`shown_parts`).
#[allow(clippy::too_many_arguments)]
fn chips_and_more(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    rects: &[Rect],
    parts: &[Chip],
    rest: &[Uuid],
    total: usize,
) {
    let wanted = parts.len() + usize::from(!rest.is_empty());
    let shown = shown_parts(rects.len(), parts.len(), wanted);
    for ((kind, id), rect) in parts.iter().zip(rects).take(shown) {
        chip(ui, p, view, st, out, *rect, *kind, *id);
    }
    let hidden = hidden_pieces(&parts[shown..], rest);
    if let Some(rect) = rects.get(shown)
        && !hidden.is_empty()
    {
        more(ui, p, view, st, *rect, &hidden, total, false);
    }
}

/// The head's or the body's picture with its caption under it (`captions`
/// lines: the maker and the kind, then the name); when none of the worn
/// pieces is one, an empty square that says the avatar shows its system
/// one.
#[allow(clippy::too_many_arguments)]
fn picture(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    rect: Rect,
    id: Option<Uuid>,
    head: bool,
    captions: usize,
) {
    let kind = if head {
        aurora_i18n::tr!("outfit-studio-body-head")
    } else {
        aurora_i18n::tr!("outfit-studio-body-mesh")
    };
    let first: Vec<(&str, egui::Color32)> = match id {
        Some(id) => {
            // no caption under a small picture: its name goes in a band
            board_thumb_band(ui, p, view, st, out, rect, id, captions == 0);
            let maker = view.info(id).and_then(|it| {
                if head {
                    body_base::head_maker(&it)
                } else {
                    body_base::body_maker(&it)
                }
            });
            match maker {
                Some(maker) => vec![(maker, p.ink), (" · ", p.muted), (kind, p.muted)],
                None => vec![(kind, p.muted)],
            }
        }
        None => {
            empty(ui, p, rect, head);
            let none = if head {
                aurora_i18n::tr!("outfit-studio-body-no-head")
            } else {
                aurora_i18n::tr!("outfit-studio-body-no-body")
            };
            vec![(none, p.muted)]
        }
    };
    if captions == 0 {
        return;
    }
    let top = rect.bottom() + CAPTION_GAP;
    let galley = line(ui, &first, 11.0, rect.width());
    ui.painter().galley(pos2(rect.left(), top), galley, p.ink);
    if let Some(id) = id
        && captions >= 2
    {
        let name = view.name(id);
        let galley = line(ui, &[(name.as_str(), p.muted)], 10.5, rect.width());
        ui.painter().galley(pos2(rect.left(), top + CAPTION_LINE), galley, p.muted);
    }
}

/// The square of a head or a body that none of the worn pieces is.
fn empty(ui: &mut egui::Ui, p: &Palette, rect: Rect, head: bool) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_body_empty", head)), Sense::hover());
    ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, p.panel);
    let glyph = if head { "mood-smile-filled" } else { "man-filled" };
    paint_glyph(
        ui,
        glyph,
        Rect::from_center_size(rect.center(), Vec2::splat(rect.width() * 0.4)),
        p.muted_dim,
    );
    let tip = if head {
        aurora_i18n::tr!("outfit-studio-body-no-head-tip")
    } else {
        aurora_i18n::tr!("outfit-studio-body-no-body-tip")
    };
    resp.on_hover_text(tip);
}

/// One piece as a chip: a body part's (`kind`) or the piece's own icon, its
/// name, and what it is at the right end when the chip is wide enough; the
/// preview, the menu and the drag of a picture on the look, no cross
/// (`board_thumb` gives a body part none either; the other pieces have
/// theirs in the place opened).
#[allow(clippy::too_many_arguments)]
fn chip(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, kind: Option<u8>, id: Uuid) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_body_chip", id)), Sense::click_and_drag());
    if resp.hovered() {
        st.goes_with.hover(id);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        ui.visuals().widgets.inactive.corner_radius,
        if resp.hovered() { p.raised } else { p.panel },
    );
    let mid = rect.center().y;
    let icon = 14.0_f32.min(rect.height() - 6.0);
    paint_glyph(
        ui,
        kind.map_or_else(|| view.glyph(id, p).0, part_icon),
        Rect::from_center_size(pos2(rect.left() + 7.0 + icon / 2.0, mid), Vec2::splat(icon)),
        p.violet_light,
    );
    let left = rect.left() + 7.0 + icon + 6.0;
    let mut right = rect.right() - 7.0;
    if rect.width() >= KIND_WIDTH {
        let says = match kind {
            Some(kind) => part_label(kind).to_owned(),
            None => view.info(id).map(|it| place_view::worn_as(view, &it)).unwrap_or_default(),
        };
        let label = line(ui, &[(says.as_str(), p.muted)], 10.5, rect.width() * 0.45);
        right -= label.size().x;
        widgets::paint_row_text(&painter, label, right, mid, p.muted);
        right -= 8.0;
    }
    let name = view.name(id);
    let galley = line(ui, &[(name.as_str(), p.ink)], 11.5, right - left);
    widgets::paint_row_text(&painter, galley, left, mid, p.ink);
    piece_controls(ui, p, view, st, out, resp, kind, id);
}

/// One system body part as a square of a small tile's row: its picture or
/// its placeholder, its kind over the foot (its name would be cut to a few
/// letters), and the controls of its chip.
#[allow(clippy::too_many_arguments)]
fn part_square(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, kind: u8, id: Uuid) {
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_body_chip", id)), Sense::click_and_drag());
    if resp.hovered() {
        st.goes_with.hover(id);
    }
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter()
        .rect_filled(rect, radius, if resp.hovered() { p.raised } else { p.panel });
    let pic = rect.shrink(2.0);
    board_layout::paint_piece(ui, p, view, st, pic, id, &view.name(id));
    board_layout::name_band(ui, p, pic, part_label(kind));
    piece_controls(ui, p, view, st, out, resp, Some(kind), id);
}

/// What a piece answers to, as a chip or a square: the preview, the menu
/// and the drag of a picture on the look, and the key that takes a piece
/// other than a body part off.
#[allow(clippy::too_many_arguments)]
fn piece_controls(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    resp: egui::Response,
    kind: Option<u8>,
    id: Uuid,
) {
    let removable = kind.is_none() && view.info(id).is_some_and(|it| !it.is_bodypart()) && !view.pinned.contains(&id);
    if removable && resp.contains_pointer() {
        st.hovered_thumb = Some(id);
    }
    let hint = match kind {
        Some(kind) => aurora_i18n::tr!("outfit-studio-body-part-tip", kind = part_label(kind)),
        None if removable => aurora_i18n::tr!("outfit-studio-preview-board-tip").to_owned(),
        None => String::new(),
    };
    let resp = preview::item_tooltip(resp, p, view, st, id, &hint);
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

/// What the base holds beyond the pictures and the chips, as one button
/// that opens the place, its names in the tooltip; `square`: "+N" alone in
/// a square, for the row of a small tile.
#[allow(clippy::too_many_arguments)]
fn more(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, hidden: &[Uuid], total: usize, square: bool) {
    /// The names the tooltip lists, one a line.
    const LISTED: usize = 8;
    let resp = ui
        .interact(rect, egui::Id::unique("outfit_studio_body_more"), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        ui.visuals().widgets.inactive.corner_radius,
        if hovered { p.violet } else { p.raised },
    );
    let color = if hovered { p.on_accent } else { p.ink };
    if square {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("+{}", hidden.len()),
            egui::FontId::proportional((rect.width() * 0.3).clamp(13.0, 22.0)),
            color,
        );
    } else {
        let mid = rect.center().y;
        let icon = 14.0_f32.min(rect.height() - 6.0);
        paint_glyph(
            ui,
            "dots-filled",
            Rect::from_center_size(pos2(rect.left() + 7.0 + icon / 2.0, mid), Vec2::splat(icon)),
            color,
        );
        let left = rect.left() + 7.0 + icon + 6.0;
        let text = aurora_i18n::tr!("outfit-studio-body-more", count = hidden.len());
        let galley = line(ui, &[(text.as_str(), color)], 11.5, rect.right() - 7.0 - left);
        widgets::paint_row_text(&painter, galley, left, mid, color);
    }
    let mut tip = vec![aurora_i18n::tr!("outfit-studio-show-all", count = total)];
    tip.extend(hidden.iter().take(LISTED).map(|id| view.name(*id)));
    if hidden.len() > LISTED {
        tip.push(format!("+{}", hidden.len() - LISTED));
    }
    if resp.on_hover_text(tip.join("\n")).clicked() {
        st.open_place = Some(Spot::Place(Place::Body));
    }
}

/// One line of text cut to `width` with an ellipsis, from sections in
/// their own colours.
fn line(ui: &egui::Ui, sections: &[(&str, egui::Color32)], size: f32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    for (text, color) in sections {
        job.append(text, 0.0, egui::TextFormat::simple(egui::FontId::proportional(size), *color));
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(1.0));
    ui.painter().layout_job(job)
}

/// The inventory's icon of a body part's wearable type.
fn part_icon(kind: u8) -> &'static str {
    match kind {
        wt::SHAPE => "Inv_BodyShape",
        wt::SKIN => "Inv_Skin",
        wt::EYES => "Inv_Eye",
        _ => "Inv_Hair",
    }
}

fn part_label(kind: u8) -> &'static str {
    match kind {
        wt::SHAPE => aurora_i18n::tr!("outfit-studio-body-shape"),
        wt::SKIN => aurora_i18n::tr!("outfit-studio-body-skin"),
        wt::EYES => aurora_i18n::tr!("outfit-studio-body-eyes"),
        _ => aurora_i18n::tr!("outfit-studio-body-hair"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(w: f32, h: f32) -> Rect {
        Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(w, h))
    }

    #[test]
    fn the_window_as_it_opens_shows_big_pictures_and_the_essential_chips() {
        // 1170 x 700: a tile of about 266 x 205, its content 250 x 167;
        // four parts and the rest want five chips, the hair base gives way
        let Plan::Pictures { pictures, captions, chips } = plan(area(250.0, 167.0), 5, true) else {
            panic!("pictures and chips");
        };
        assert_eq!(pictures[0].width(), 97.0);
        assert_eq!(pictures[0].left(), 25.0, "the pictures in the middle");
        assert_eq!(pictures[1].left(), 128.0);
        assert_eq!(captions, 1);
        assert_eq!(chips.len(), 4, "shape, skin, eyes and the more");
        assert!(chips.iter().all(|c| c.top() >= 97.0 + caption_height(1) && c.bottom() <= 167.0));
        assert_eq!(chips[0].width(), 122.0);
    }

    #[test]
    fn a_maximised_window_shows_every_part_under_large_named_pictures() {
        // 1915 x 1000: a tile of about 461 x 400, its content 445 x 362
        let Plan::Pictures { pictures, captions, chips } = plan(area(445.0, 362.0), 5, true) else {
            panic!("pictures and chips");
        };
        assert_eq!(pictures[0].width(), 219.0);
        assert_eq!(pictures[0].top(), 4.0, "the whole in the middle of the height");
        assert_eq!(captions, 2);
        assert_eq!(chips.len(), 5, "four parts and the more, in two columns");
        assert_eq!(chips[0].width(), 219.0);
        assert!(chips[0].width() >= KIND_WIDTH);
        assert_eq!(chips[4].width(), 445.0, "the more alone on its row");
        assert!(
            chips
                .iter()
                .all(|c| c.top() >= pictures[0].bottom() + caption_height(2) && c.bottom() <= 362.0)
        );
    }

    #[test]
    fn a_wide_low_tile_lists_the_chips_beside_the_pictures() {
        let Plan::Pictures { pictures, chips, .. } = plan(area(445.0, 120.0), 5, true) else {
            panic!("pictures and chips");
        };
        assert_eq!(pictures[0].width(), 104.0);
        assert_eq!(pictures[0].left(), 0.0);
        assert_eq!(chips.len(), 4);
        assert!(
            chips
                .iter()
                .all(|c| c.left() >= pictures[1].right() && c.right() <= 445.0 && c.bottom() <= 120.0)
        );
    }

    #[test]
    fn a_small_tile_keeps_its_pictures_and_says_how_many_more() {
        // 980 x 560, the least size: a tile of about 175 x 150
        let Plan::Pictures { pictures, chips, .. } = plan(area(159.0, 112.0), 5, true) else {
            panic!("pictures and chips");
        };
        assert_eq!(pictures[0].width(), 68.0);
        assert_eq!(chips.len(), 1, "the more alone");
        assert_eq!(chips[0].width(), 159.0);
        // a place at its least height: one row of squares
        assert_eq!(plan(area(159.0, 46.0), 5, true), Plan::Row { side: 46.0 });
    }

    #[test]
    fn a_low_wide_tile_shows_the_parts_as_squares_beside_the_pictures() {
        // one chip would fit beside the pictures, and say "+5 more"
        assert_eq!(plan(area(261.0, 46.0), 5, true), Plan::Row { side: 46.0 });
        assert_eq!(squares(261.0, 46.0), 5, "the head, the body, the shape, the skin and the more");
        assert_eq!(shown_parts(3, 4, 5), 2);
        assert_eq!(shown_parts(5, 4, 5), 4, "all of them, and the more");
        assert_eq!(shown_parts(0, 4, 5), 0);
        // the more alone is all that is left out: the chip says as much
        let Plan::Pictures { chips, .. } = plan(area(261.0, 46.0), 1, true) else {
            panic!("pictures and a chip");
        };
        assert_eq!(chips.len(), 1);
    }

    #[test]
    fn a_few_further_pieces_have_chips_of_their_own_and_many_a_more() {
        let id = Uuid::from_u128;
        let mut base = Base {
            shape: Some(id(1)),
            eyes: Some(id(2)),
            rest: vec![id(3)],
            ..Base::default()
        };
        let parts = [(Some(wt::SHAPE), id(1)), (Some(wt::EYES), id(2))];
        let (chips, rest) = chips_of(&base);
        assert_eq!(chips, [parts[0], parts[1], (None, id(3))]);
        assert!(rest.is_empty(), "no \"+1 more\"");
        base.rest = (3..7).map(id).collect();
        let (chips, rest) = chips_of(&base);
        assert_eq!(chips, parts);
        assert_eq!(rest.len(), 4);
    }

    #[test]
    fn a_head_and_a_body_alone_are_as_large_as_the_tile_allows() {
        let Plan::Pictures { pictures, chips, .. } = plan(area(250.0, 167.0), 0, true) else {
            panic!("pictures");
        };
        assert_eq!(pictures[0].width(), 122.0);
        assert!(chips.is_empty());
    }

    #[test]
    fn a_system_avatar_shows_its_chips_alone() {
        let Plan::Chips(chips) = plan(area(250.0, 54.0), 5, false) else {
            panic!("chips alone");
        };
        assert_eq!(chips.len(), 4, "three parts and the more in two rows of two");
        assert_eq!(chips[0].height(), 25.0);
    }

    #[test]
    fn a_last_chip_alone_on_its_row_takes_the_whole_row() {
        let chips = chip_rects(area(240.0, 52.0), 3);
        assert_eq!(chips.len(), 3);
        assert_eq!(chips[0].width(), 117.0);
        assert_eq!(chips[2].width(), 240.0);
        assert_eq!(chips[2].top(), chips[0].bottom() + ROW_GAP);
        assert!(chip_rects(area(240.0, 10.0), 3).is_empty(), "no room for one chip");
    }
}
