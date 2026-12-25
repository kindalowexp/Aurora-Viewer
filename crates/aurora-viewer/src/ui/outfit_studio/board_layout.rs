//! How the look board shares its room (`board_panel`): two columns of
//! places (`Place::LEFT`, `Place::RIGHT`, the user's own places taking
//! turns under them), the spotlight between them on a wide board, and each
//! place as tall as what it holds asks: an empty place shrinks to its
//! header and the drop hint, the underwear and the stockings to one slim
//! row until a piece for them is carried (`need_of`), a crowded one gets the
//! room for its pictures.
//! When even the compact heights do not fit, the board scrolls instead of
//! leaving places out of sight. Inside a place: the header every tile
//! shares (`tile_header`, `opener`), what an empty place asks for
//! (`empty_place`), and the pieces' names, broken between words only
//! (`word_rows`), under, beside (`Beside`) or over (`name_band`) their
//! pictures. Aurora's own, like the window.

use super::*;

/// Between two places, and between a column and the middle.
pub(super) const GAP: f32 = 8.0;
/// An empty place: its header and the drop hint, still a target for a card.
pub(super) const EMPTY: f32 = 64.0;
/// An empty place most looks leave empty (`slim`): its header alone, the
/// drop hint at its end (`slim_hint`). While a piece that goes there is
/// carried it opens to `EMPTY`, as far as the column has the room.
pub(super) const SLIM: f32 = 30.0;
/// Seconds a slim place takes to open and to close again.
const SLIM_TIME: f32 = 0.12;
/// The least height of a place that holds something: its header and a row
/// of small pictures. Below it the board scrolls.
pub(super) const LEAST: f32 = 84.0;
/// A board wider than this gets the spotlight between its columns; a
/// narrower one keeps its width for the two columns of places.
const WIDE: f32 = 900.0;
/// The spotlight's share of a wide board, and its bounds.
const MIDDLE_SHARE: f32 = 0.27;
const MIDDLE_MIN: f32 = 220.0;
const MIDDLE_MAX: f32 = 480.0;
/// A place's frame as `tile()` draws it, for the height it asks: the header
/// above the pictures, the margin around them and the gap between two.
const HEAD: f32 = 30.0;
const PAD: f32 = 8.0;
const PIC_GAP: f32 = 6.0;
/// The rows of pictures a place asks room for; the rest shows behind its
/// "+N" and in the opened place.
const MAX_ROWS: usize = 5;
/// Room kept at the right of the header row for the count of pieces.
const COUNT_ROOM: f32 = 76.0;
/// While a card is carried this close to the board's top or bottom edge,
/// the board scrolls towards it, at this many points a second.
const CARRY_ZONE: f32 = 28.0;
const CARRY_RATE: f32 = 520.0;
/// The room kept at the right end of a tile's header for a small button:
/// the Shuffle's lock on the places it may change (`shuffle::lock`), the
/// lock to add left of it (`place_lock`), the least room of the picker of
/// base outfits on the body's (`body_tile`).
pub(super) const HEADER_SLOT: f32 = 24.0;
/// The mark that says a header opens its place, shown under the pointer.
const OPENS: f32 = 12.0;
/// From this side on, a picture-less piece's placeholder writes its brand
/// (`placeholder::paint`); under it the brand's longest word would have to
/// be broken or shrunk past reading, so the square shows its icon and the
/// piece's name goes in a band at its foot (`name_band`), beside it
/// (`Beside`) or under it (`tile_grid`).
pub(super) const BRAND_FROM: f32 = 96.0;
/// The band that names a piece over its picture's foot, and the least
/// picture that takes one.
pub(super) const BAND: f32 = 16.0;
const BAND_FROM: f32 = 36.0;
/// The names beside the pictures (`Beside`): between a picture and its
/// name, the least room of a name, between two cells across, the largest
/// picture, and how far the pictures may shrink below the side the grid
/// would give them to make room for their names.
const TEXT_GAP: f32 = 8.0;
const NAME_ROOM: f32 = 56.0;
const CELL_GAP: f32 = 8.0;
const BESIDE_MAX: f32 = 160.0;
const KEEP_SIDE: f32 = 0.7;
/// A name beside its picture takes at most this many rows; where the piece
/// is worn takes one more.
const NAME_ROWS: usize = 3;
const LABEL_SIZE: f32 = 12.0;
const KIND_SIZE: f32 = 11.0;
/// Between a picture and the name under it, as `tile_grid` leaves room.
const UNDER_GAP: f32 = 3.0;

/// Where the two columns and the middle go across the board.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Columns {
    /// The width of each column of places.
    pub column: f32,
    /// The spotlight's width; zero on a narrow board, which has none.
    pub middle: f32,
}

impl Columns {
    pub(super) fn across(width: f32) -> Self {
        let middle = if width > WIDE {
            (width * MIDDLE_SHARE).clamp(MIDDLE_MIN, MIDDLE_MAX)
        } else {
            0.0
        };
        let column = ((width - between(middle)) / 2.0).max(0.0);
        Columns { column, middle }
    }

    /// The left edge of the right column, from the board's left edge.
    pub(super) fn right(&self) -> f32 {
        self.column + between(self.middle)
    }

    /// The left edge of the middle, from the board's left edge.
    pub(super) fn middle_left(&self) -> f32 {
        self.column + GAP
    }
}

/// The room between the two columns: a gap, or the middle with a gap on
/// each side.
fn between(middle: f32) -> f32 {
    if middle > 0.0 { middle + 2.0 * GAP } else { GAP }
}

/// What a place asks of its column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Need {
    /// Never less than this.
    pub least: f32,
    /// Its pictures at a comfortable size.
    pub want: f32,
    /// Its rows of pictures: its share of the room left once every place
    /// has what it wants; none for an empty place, which stays compact.
    pub rows: f32,
    /// Taller than this, its pictures grow no more: what is left past it
    /// goes to the other places first.
    pub most: f32,
}

/// What a place holding `count` pieces asks of a column `column` wide.
pub(super) fn need(count: usize, column: f32) -> Need {
    if count == 0 {
        return Need {
            least: EMPTY,
            want: EMPTY,
            rows: 0.0,
            most: EMPTY,
        };
    }
    let side = side(column);
    let inner = (column - 2.0 * PAD).max(side);
    let per_row = ((inner + PIC_GAP) / (side + PIC_GAP)).floor().max(1.0) as usize;
    let rows = count.div_ceil(per_row).min(MAX_ROWS);
    let want = (HEAD + rows as f32 * (side + PIC_GAP) - PIC_GAP + PAD).max(LEAST);
    Need {
        least: LEAST,
        want,
        rows: rows as f32,
        most: (HEAD + tile_grid::tallest(inner, count) + PAD).max(want),
    }
}

/// The places that take one slim row while they are empty: with five places
/// a column, the clothes over and under them keep the room for their
/// pictures, and the least window shows them all.
pub(super) const SLIM_PLACES: [Place; 2] = [Place::Underwear, Place::Stockings];

/// Whether `spot` is one of `SLIM_PLACES`.
pub(super) fn slim(spot: &Spot) -> bool {
    matches!(spot, Spot::Place(place) if SLIM_PLACES.contains(place))
}

/// `need` for the place `spot`; `open`: how far the slim places are open,
/// 0 to 1 (`opening`). A slim place never asks for more than it had at the
/// least, so opening it makes no board scroll that did not; where the
/// column has room to spare it stands open all the time (`fit`).
pub(super) fn need_of(spot: &Spot, count: usize, column: f32, open: f32) -> Need {
    if count == 0 && slim(spot) {
        return Need {
            least: SLIM,
            want: SLIM + (EMPTY - SLIM) * open.clamp(0.0, 1.0),
            rows: 0.0,
            most: EMPTY,
        };
    }
    let mut need = need(count, column);
    if count > 0 && *spot == Spot::Place(Place::Body) {
        // its two pictures and the chips under them, laid out its own way
        need.most = (HEAD + body_tile::tallest(column - 2.0 * PAD) + PAD).max(need.want);
    }
    need
}

/// How far the slim place `spot` is open now: shut while nothing is
/// carried, open while a piece it `takes` is (`drag::Landing::takes`),
/// sliding between the two. A piece that goes elsewhere opens nothing, so
/// the places it may be meant for stay where they are.
pub(super) fn opening(ctx: &egui::Context, spot: &Spot, takes: bool) -> f32 {
    ctx.animate_bool_with_time(egui::Id::unique(("outfit_studio_slim", spot)), takes, SLIM_TIME)
}

/// Whether a card of the Studio or an item of the inventory is carried.
fn carrying(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_any_payload(ctx) || inventory::drag::carried_ids(ctx).is_some()
}

/// The side of a picture the height a place asks is reckoned with: four
/// to a row of the column, within sensible bounds.
fn side(column: f32) -> f32 {
    ((column - 2.0 * PAD - 3.0 * PIC_GAP) / 4.0).clamp(64.0, 120.0)
}

fn gaps(count: usize) -> f32 {
    GAP * count.saturating_sub(1) as f32
}

/// The height of a column whose places all have their least height.
fn least(needs: &[Need]) -> f32 {
    needs.iter().map(|n| n.least).sum::<f32>() + gaps(needs.len())
}

/// The heights of a column's places in `height`: each its least, then
/// towards what it wants, all in the same proportion, then what is left to
/// the places that hold something, by their rows of pictures, so the
/// pictures grow alike, up to where they grow no more (`Need::most`). What
/// a tall column has left after that opens its slim places, then goes to
/// every place alike, so the column ends with the board. `None` when even
/// the least heights do not fit.
pub(super) fn fit(needs: &[Need], height: f32) -> Option<Vec<f32>> {
    let floor = least(needs);
    if floor > height + 0.5 {
        return None;
    }
    let mut out: Vec<f32> = needs.iter().map(|n| n.least).collect();
    let mut extra = (height - floor).max(0.0);
    let short: f32 = needs.iter().map(|n| n.want - n.least).sum();
    if short > 0.0 {
        let share = (extra / short).min(1.0);
        for (h, n) in out.iter_mut().zip(needs) {
            *h += (n.want - n.least) * share;
        }
        extra = (extra - short * share).max(0.0);
    }
    extra = grow(&mut out, needs, extra, |n| n.rows);
    extra = grow(&mut out, needs, extra, |n| if n.rows > 0.0 { 0.0 } else { 1.0 });
    let alike = extra / needs.len().max(1) as f32;
    for h in &mut out {
        *h += alike;
    }
    Some(out)
}

/// Shares `extra` between the places by their `weight`, none past its
/// `Need::most`: what one of them does not take goes to the others. Returns
/// what is left once every one of them is as tall as it gets.
fn grow(heights: &mut [f32], needs: &[Need], mut extra: f32, weight: impl Fn(&Need) -> f32) -> f32 {
    // each round uses the extra up or brings one more place to its most
    for _ in 0..needs.len() {
        let open = |h: f32, n: &Need| if n.most - h > 0.01 { weight(n) } else { 0.0 };
        let sum: f32 = heights.iter().zip(needs).map(|(h, n)| open(*h, n)).sum();
        if extra <= 0.01 || sum <= 0.0 {
            break;
        }
        let each = extra / sum;
        for (h, n) in heights.iter_mut().zip(needs) {
            let more = (each * open(*h, n)).min((n.most - *h).max(0.0));
            *h += more;
            extra -= more;
        }
    }
    extra.max(0.0)
}

/// The heights of the places of both columns on a board `height` tall, and
/// the height of the whole: `height` when both columns fit; else taller,
/// the board scrolling just as far as it must: the fuller column's places
/// at their least heights, the other column stretched to end with it. The
/// step from a squeezed board to a scrolled one is smooth as the window
/// shrinks.
pub(super) fn heights(left: &[Need], right: &[Need], height: f32) -> ([Vec<f32>; 2], f32) {
    if let (Some(l), Some(r)) = (fit(left, height), fit(right, height)) {
        return ([l, r], height);
    }
    let total = least(left).max(least(right)).max(height);
    let floors = |needs: &[Need]| needs.iter().map(|n| n.least).collect::<Vec<f32>>();
    let l = fit(left, total).unwrap_or_else(|| floors(left));
    let r = fit(right, total).unwrap_or_else(|| floors(right));
    ([l, r], total)
}

/// "Your look", the hint, and how many pieces the places hold on the right;
/// the hint gives way first on a narrow board.
pub(super) fn header(ui: &mut egui::Ui, p: &Palette, pieces: usize) {
    ui.horizontal(|ui| {
        widgets::section_header(ui, p, "Inv_LookFolderOpen", aurora_i18n::tr!("outfit-studio-your-look"));
        let room = (ui.available_width() - COUNT_ROOM).max(0.0);
        ui.scope(|ui| {
            ui.set_max_width(room);
            ui.add(egui::Label::new(RichText::new(aurora_i18n::tr!("outfit-studio-live")).size(11.0).color(p.muted)).truncate());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let count = aurora_i18n::tr!("outfit-studio-board-count", count = pieces);
            ui.label(RichText::new(count).size(11.0).color(p.muted));
        });
    });
}

/// While a card or an inventory item is carried near the top or the bottom
/// of the board's `visible` part, the board scrolls that way, so a place out
/// of sight can still take the drop. Called inside the board's scroll area,
/// after anything in it that scrolls on its own, so the board's takes the
/// delta.
pub(super) fn carry_scroll(ui: &egui::Ui, visible: Rect, content: Rect) {
    let up = content.top() < visible.top() - 0.5;
    let down = content.bottom() > visible.bottom() + 0.5;
    if !up && !down {
        return;
    }
    let ctx = ui.ctx();
    let Some(pos) = ctx.pointer_latest_pos().filter(|pos| carrying(ctx) && visible.contains(*pos)) else {
        return;
    };
    // content moving down shows what is above the view
    let direction = if up && pos.y < visible.top() + CARRY_ZONE {
        1.0
    } else if down && pos.y > visible.bottom() - CARRY_ZONE {
        -1.0
    } else {
        return;
    };
    let dt = ui.input(|i| i.stable_dt).min(0.1);
    ui.scroll_with_delta_animation(Vec2::new(0.0, direction * CARRY_RATE * dt), egui::style::ScrollAnimation::none());
    ctx.request_repaint();
}

/// The room a tile's header keeps at its right end (`HEADER_SLOT` a
/// button): the lock of a place the Shuffle may change and the lock to add
/// beside it (`place_lock`), alone on the underwear and the stockings, the
/// picker of base outfits on the body; none on the other places.
pub(super) fn header_reserve(spot: &Spot) -> f32 {
    match spot {
        Spot::Place(Place::Body) => HEADER_SLOT,
        Spot::Place(place) => {
            let locks = usize::from(model::shuffle::lockable(*place)) + usize::from(board::add_lockable(*place));
            locks as f32 * HEADER_SLOT
        }
        _ => 0.0,
    }
}

/// The part of a tile's `header` that opens its place: all of it but the
/// room `reserve` keeps for a button at its right end.
fn open_area(header: Rect, reserve: f32) -> Rect {
    Rect::from_min_max(header.min, pos2((header.right() - reserve).max(header.left()), header.max.y))
}

/// The header of a place's tile `rect`, the same on every place, the
/// body's included: the place's icon, its name cut with "…" before the room
/// `reserve` keeps on the right, and how many pieces it holds, muted, as
/// the side panel's sections count theirs. Under the pointer, a place that
/// holds something lights its header and shows the mark that it opens.
/// Returns the header's row and whether the name was cut (`opener` then
/// shows it whole).
#[allow(clippy::too_many_arguments)]
pub(super) fn tile_header(
    ui: &egui::Ui,
    painter: &egui::Painter,
    p: &Palette,
    rect: Rect,
    icon: &str,
    label: &str,
    count: usize,
    reserve: f32,
) -> (Rect, bool) {
    let header = Rect::from_min_size(rect.min + Vec2::new(8.0, 6.0), Vec2::new((rect.width() - 16.0).max(0.0), 18.0));
    let open = open_area(header, reserve);
    let hot = count > 0 && !egui::DragAndDrop::has_any_payload(ui.ctx()) && ui.rect_contains_pointer(open);
    if hot {
        painter.rect_filled(open.expand2(Vec2::new(4.0, 2.0)), ui.visuals().window_corner_radius, p.raised);
    }
    let middle = header.center().y;
    widgets::paint_glyph(painter, icon, pos2(header.left() + 8.0, middle), 16.0, p.violet_light);
    let font = widgets::control_font(ui, 13.0);
    let left = header.left() + 22.0;
    let mark = if hot { OPENS + 6.0 } else { 0.0 };
    // no count on an empty place, like the side panel's sections
    let counted = (count > 0).then(|| painter.layout_no_wrap(format!(" · {count}"), font.clone(), p.muted));
    let counted_width = counted.as_ref().map_or(0.0, |g| g.size().x);
    let named = widgets::elided_galley(
        ui,
        RichText::new(label).font(font).color(p.ink),
        (open.right() - mark - left - counted_width).max(0.0),
    );
    let cut = named.elided;
    let after = left + named.size().x;
    widgets::paint_row_text(painter, named, left, middle, p.ink);
    if let Some(counted) = counted {
        widgets::paint_row_text(painter, counted, after, middle, p.muted);
    }
    if hot {
        widgets::paint_glyph(painter, "arrows-maximize", pos2(open.right() - OPENS / 2.0, middle), OPENS, p.ink);
    }
    (header, cut)
}

/// The click on a tile's header that opens its place over the board, on
/// the part of the header the room `reserve` leaves (`tile_header`); its
/// tooltip names the place whole when the header cut it. An empty place
/// opens nothing.
#[allow(clippy::too_many_arguments)]
pub(super) fn opener(ui: &egui::Ui, st: &mut State, spot: &Spot, header: Rect, reserve: f32, label: &str, cut: bool, count: usize) {
    let area = open_area(header, reserve);
    if count == 0 {
        if cut {
            ui.interact(area, egui::Id::unique(("outfit_studio_open", spot)), Sense::hover())
                .on_hover_text(label);
        }
        return;
    }
    let opener = ui
        .interact(area, egui::Id::unique(("outfit_studio_open", spot)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let show = aurora_i18n::tr!("outfit-studio-show-all", count = count);
    let tip = if cut { format!("{label}\n{show}") } else { show };
    if opener.on_hover_text(tip).clicked() {
        st.open_place = Some(spot.clone());
    }
}

/// What to drop on an empty place, in the words of the place: "Drag shoes
/// here" rather than a bare "Drag here", so a new user sees what each
/// place is for.
pub(super) fn empty_hint(view: &View, spot: &Spot) -> String {
    match spot {
        Spot::Place(place) => match place {
            Place::Body => aurora_i18n::tr!("outfit-studio-empty-body"),
            Place::Hair => aurora_i18n::tr!("outfit-studio-empty-hair"),
            Place::Top => aurora_i18n::tr!("outfit-studio-empty-top"),
            Place::Bottom => aurora_i18n::tr!("outfit-studio-empty-bottom"),
            Place::Dress => aurora_i18n::tr!("outfit-studio-empty-combo"),
            Place::Underwear => aurora_i18n::tr!("outfit-studio-empty-underwear"),
            Place::Stockings => aurora_i18n::tr!("outfit-studio-empty-stockings"),
            Place::Shoes => aurora_i18n::tr!("outfit-studio-empty-shoes"),
            Place::Jewelry => aurora_i18n::tr!("outfit-studio-empty-jewelry"),
            Place::Accessories => aurora_i18n::tr!("outfit-studio-empty-accessories"),
            // never a tile of the board: the side panel lists them
            Place::Alpha | Place::Hud => aurora_i18n::tr!("outfit-studio-drop-here"),
        }
        .to_string(),
        Spot::Own(id) => aurora_i18n::tr!("outfit-studio-empty-own", place = category_label(view.data, id)),
    }
}

/// The least height of an empty place's body that takes a hint of its own.
const HINT_FROM: f32 = 10.0;

/// The hint of an empty place that is one slim row (`SLIM`): what to drop
/// there (`empty_hint`), muted, at the end of its `header` after the name
/// `label`; left out when the room `reserve` leaves would cut it. Nothing
/// once the place's `body` is tall enough for `empty_place`.
#[allow(clippy::too_many_arguments)]
pub(super) fn slim_hint(
    ui: &egui::Ui,
    painter: &egui::Painter,
    p: &Palette,
    header: Rect,
    body: Rect,
    reserve: f32,
    label: &str,
    hint: &str,
) {
    if body.height() >= HINT_FROM {
        return;
    }
    let named = painter.layout_no_wrap(label.to_owned(), widgets::control_font(ui, 13.0), p.ink);
    let right = open_area(header, reserve).right();
    // the name as `tile_header` lays it, then a gap
    let room = right - (header.left() + 22.0 + named.size().x + 12.0);
    let words = widgets::elided_galley(
        ui,
        RichText::new(hint).font(egui::FontId::proportional(11.5)).color(p.muted),
        room.max(0.0),
    );
    if words.elided {
        return;
    }
    let left = right - words.size().x;
    widgets::paint_row_text(painter, words, left, header.center().y, p.muted);
}

/// An empty place: its icon over what to drop there (`empty_hint`), muted,
/// in the middle of its `body`, the words on two rows at most and never
/// broken inside one; on a low tile the icon goes before the words on one
/// row.
pub(super) fn empty_place(ui: &egui::Ui, painter: &egui::Painter, p: &Palette, body: Rect, icon: &str, hint: &str) {
    if body.width() < 24.0 || body.height() < HINT_FROM {
        return;
    }
    let font = egui::FontId::proportional(11.5);
    let line = ui.fonts_mut(|f| f.row_height(&font));
    let side = (body.height() * 0.4).min(30.0);
    if side >= 16.0 && body.height() >= side + 6.0 + line {
        let lines = if body.height() >= side + 6.0 + 2.0 * line { 2 } else { 1 };
        let rows = word_rows(hint, body.width() - 8.0, lines, |s| {
            painter.layout_no_wrap(s.to_owned(), font.clone(), p.muted).size().x
        });
        let height = side + 6.0 + rows.len() as f32 * line;
        let top = (body.center().y - height / 2.0).max(body.top());
        widgets::paint_glyph(painter, icon, pos2(body.center().x, top + side / 2.0), side, p.muted_dim);
        paint_rows(
            painter,
            pos2(body.center().x, top + side + 6.0),
            rows,
            &font,
            p.muted,
            body.width() - 8.0,
            true,
        );
        return;
    }
    // one row: a small icon, then the words cut to what is left
    let icon_side = 14.0_f32.min(body.height());
    let words = widgets::elided_galley(ui, RichText::new(hint).font(font).color(p.muted), body.width() - icon_side - 6.0);
    let width = icon_side + 6.0 + words.size().x;
    let left = body.center().x - width / 2.0;
    let middle = body.center().y;
    widgets::paint_glyph(painter, icon, pos2(left + icon_side / 2.0, middle), icon_side, p.muted_dim);
    widgets::paint_row_text(painter, words, left + icon_side + 6.0, middle, p.muted);
}

/// The rows `text` breaks into at `width`, `lines` at most, as `measure`
/// measures a text: between whole words only. A word wider than a row
/// stays alone on it, for the painter to end it with "…" (`paint_rows`),
/// rather than go on to the next row in pieces ("LEDERJACK" over "E"); the
/// last row takes every word left, cut the same way.
fn word_rows(text: &str, width: f32, lines: usize, measure: impl Fn(&str) -> f32) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut rows: Vec<String> = Vec::new();
    let mut next = 0;
    while next < words.len() && rows.len() < lines {
        if rows.len() + 1 == lines {
            rows.push(words[next..].join(" "));
            break;
        }
        let mut row = words[next].to_string();
        next += 1;
        while let Some(word) = words.get(next) {
            let longer = format!("{row} {word}");
            if measure(&longer) > width {
                break;
            }
            row = longer;
            next += 1;
        }
        rows.push(row);
    }
    rows
}

/// Paints `rows` (`word_rows`) one under the other from `at`, their top
/// left, or the middle of their top when `centred`; a row wider than
/// `width` is cut with "…". Returns the height painted and whether some of
/// the text did not show.
fn paint_rows(
    painter: &egui::Painter,
    at: egui::Pos2,
    rows: Vec<String>,
    font: &egui::FontId,
    color: egui::Color32,
    width: f32,
    centred: bool,
) -> (f32, bool) {
    let mut y = at.y;
    let mut cut = false;
    for row in rows {
        let mut job = egui::text::LayoutJob::simple(row, font.clone(), color, width.max(1.0));
        job.wrap.max_rows = 1;
        job.wrap.overflow_character = Some('…');
        let galley = painter.layout_job(job);
        cut |= galley.elided;
        let x = if centred { at.x - galley.size().x / 2.0 } else { at.x };
        let height = galley.size().y;
        painter.galley(pos2(x, y), galley, color);
        y += height;
    }
    (y - at.y, cut)
}

/// `text` painted from `at`, its top left, on `lines` rows of `width` at
/// most, broken between words only (`word_rows`). Returns the height
/// painted and whether some of the text did not show.
pub(super) fn paint_words(
    painter: &egui::Painter,
    at: egui::Pos2,
    text: &str,
    font: &egui::FontId,
    color: egui::Color32,
    width: f32,
    lines: usize,
) -> (f32, bool) {
    let rows = word_rows(text, width, lines, |s| {
        painter.layout_no_wrap(s.to_owned(), font.clone(), color).size().x
    });
    paint_rows(painter, at, rows, font, color, width, false)
}

/// The name of a piece under its picture `pic` on a place of the look, on
/// `lines` rows, broken between words only: the room `tile_grid::fit`
/// keeps for it. `width`, the room free under the picture, its own width
/// where others stand beside it: a name cut at the picture's width takes it
/// all, in the middle under the picture.
pub(super) fn name_under(painter: &egui::Painter, p: &Palette, pic: Rect, width: f32, name: &str, lines: usize) {
    let font = egui::FontId::proportional(tile_grid::NAME_SIZE);
    let top = pic.bottom() + UNDER_GAP;
    let (rows, cut) = under_rows(painter, p, name, pic.width(), lines);
    if width <= pic.width() || !cut {
        paint_rows(painter, pos2(pic.left(), top), rows, &font, p.ink, pic.width(), false);
        return;
    }
    let (rows, _) = under_rows(painter, p, name, width, lines);
    paint_rows(painter, pos2(pic.center().x, top), rows, &font, p.ink, width, true);
}

/// The rows of a name under a picture (`name_under`), and whether one of
/// them is cut at `width`.
fn under_rows(painter: &egui::Painter, p: &Palette, name: &str, width: f32, lines: usize) -> (Vec<String>, bool) {
    let font = egui::FontId::proportional(tile_grid::NAME_SIZE);
    let measure = |s: &str| painter.layout_no_wrap(s.to_owned(), font.clone(), p.ink).size().x;
    let rows = word_rows(name, width, lines, measure);
    let cut = rows.iter().any(|row| measure(row) > width);
    (rows, cut)
}

/// Whether the name of a piece is cut under a picture `side` wide.
pub(super) fn cut_under(painter: &egui::Painter, p: &Palette, name: &str, side: f32, lines: usize) -> bool {
    under_rows(painter, p, name, side, lines).1
}

/// The pieces of a place laid out with their names beside their pictures:
/// on a tile wide for its height (a place of one or two pieces at the
/// window's opening size) the grid's pictures (`tile_grid::fit`) are too
/// small to carry a name under them, while most of the width is empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Beside {
    /// The side of each picture, in whole points.
    pub side: f32,
    pub cols: usize,
    pub rows: usize,
}

/// The pieces' pictures with their names beside them in `width` ×
/// `height`, for `count` pieces whose grid would give pictures of `grid`
/// and no names: the layout with the largest pictures that leaves each name
/// `NAME_ROOM`, its pictures at least `THUMB` and not much smaller than the
/// grid's (`KEEP_SIDE`); none when no layout does. The fewest columns win a
/// tie, for the longest names.
pub(super) fn beside(width: f32, height: f32, count: usize, grid: f32) -> Option<Beside> {
    let mut best: Option<Beside> = None;
    for cols in 1..=count {
        let rows = count.div_ceil(cols);
        let down = (height - (rows - 1) as f32 * PIC_GAP) / rows as f32;
        let cell = (width - (cols - 1) as f32 * CELL_GAP) / cols as f32;
        let side = down.min(BESIDE_MAX).min(cell - TEXT_GAP - NAME_ROOM).floor();
        if side < THUMB {
            continue;
        }
        if best.is_none_or(|b| side > b.side) {
            best = Some(Beside { side, cols, rows });
        }
    }
    best.filter(|b| b.side >= grid * KEEP_SIDE)
}

impl Beside {
    /// The width of a cell (a picture and its name) across `body`.
    fn cell_width(&self, body: Rect) -> f32 {
        let cols = self.cols.max(1);
        ((body.width() - (cols - 1) as f32 * CELL_GAP) / cols as f32).floor()
    }

    /// The picture of piece `i` and the room of its name beside it, in
    /// rows from the top of the block set in the middle of `body`'s height.
    pub(super) fn cell(&self, body: Rect, i: usize) -> (Rect, Rect) {
        let cols = self.cols.max(1);
        let (col, row) = (i % cols, i / cols);
        let block = self.rows as f32 * self.side + self.rows.saturating_sub(1) as f32 * PIC_GAP;
        let top = (body.center().y - block / 2.0).round().max(body.top());
        let cell = self.cell_width(body);
        let left = body.left() + col as f32 * (cell + CELL_GAP);
        let pic = Rect::from_min_size(pos2(left, top + row as f32 * (self.side + PIC_GAP)), Vec2::splat(self.side));
        let text = Rect::from_min_max(pos2(pic.right() + TEXT_GAP, pic.top()), pos2(left + cell, pic.bottom()));
        (pic, text)
    }
}

/// The name of a piece in the room `room` beside its picture (`Beside`):
/// as many rows as the picture is tall, `NAME_ROWS` at most, broken between
/// words only, and where it is worn under it, muted (`place_view::worn_as`);
/// the whole in the middle of the picture's height, the whole name on
/// hover when it is cut.
pub(super) fn piece_label(ui: &egui::Ui, painter: &egui::Painter, p: &Palette, view: &View, room: Rect, id: Uuid) {
    if room.width() < 8.0 {
        return;
    }
    let name = view.name(id);
    let name_font = egui::FontId::proportional(LABEL_SIZE);
    let kind_font = egui::FontId::proportional(KIND_SIZE);
    let (line, kind_line) = ui.fonts_mut(|f| (f.row_height(&name_font), f.row_height(&kind_font)));
    let kind = view.info(id).map(|it| super::place_view::worn_as(view, &it)).unwrap_or_default();
    let with_kind = !kind.is_empty() && room.height() >= line + kind_line;
    let kind_height = if with_kind { kind_line } else { 0.0 };
    let lines = (((room.height() - kind_height) / line).floor().max(1.0) as usize).min(NAME_ROWS);
    let rows = word_rows(&name, room.width(), lines, |s| {
        painter.layout_no_wrap(s.to_owned(), name_font.clone(), p.ink).size().x
    });
    let height = rows.len().max(1) as f32 * line + kind_height;
    let top = (room.center().y - height / 2.0).max(room.top());
    let (named, mut cut) = paint_rows(painter, pos2(room.left(), top), rows, &name_font, p.ink, room.width(), false);
    if with_kind {
        let kind_rows = vec![kind];
        let (_, kind_cut) = paint_rows(
            painter,
            pos2(room.left(), top + named),
            kind_rows,
            &kind_font,
            p.muted,
            room.width(),
            false,
        );
        cut |= kind_cut;
    }
    if cut {
        ui.interact(room, egui::Id::unique(("outfit_studio_piece_label", id)), Sense::hover())
            .on_hover_text(name);
    }
}

/// A piece's picture in `rect` on the look side (the places, the opened
/// place, the spotlight, "Goes with it"): its own (`item_picture`), else
/// its placeholder, which writes the brand only from `BRAND_FROM` up.
/// True when it has a picture of its own.
pub(super) fn paint_piece(ui: &egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, id: Uuid, name: &str) -> bool {
    match item_picture(st, view, id) {
        Some(t) => {
            paint_cover(ui, rect, t);
            true
        }
        None => {
            let brand = if rect.width().min(rect.height()) >= BRAND_FROM { name } else { "" };
            placeholder::paint(ui, p, rect, brand, view.glyph(id, p));
            false
        }
    }
}

/// Whether a piece's picture of `side` shows its name in a band
/// (`name_band`) where no name shows around it: always on a small
/// placeholder, whose brand gives way (`BRAND_FROM`) and which would say
/// nothing but its kind, and under the pointer on the rest.
pub(super) fn wants_band(pictured: bool, hovered: bool, side: f32) -> bool {
    hovered || (!pictured && side < BRAND_FROM)
}

/// A piece's name over the foot of its picture `pic`, on a veil of the
/// panel, on one row cut with "…": never broken inside a word. Nothing on
/// a picture too small to carry it. A tag the name starts with
/// (`past_tag`) gives way to what tells the piece.
pub(super) fn name_band(ui: &egui::Ui, p: &Palette, pic: Rect, name: &str) {
    if pic.width().min(pic.height()) < BAND_FROM || name.is_empty() {
        return;
    }
    let height = (pic.height() * 0.3).clamp(13.0, BAND);
    let band = Rect::from_min_max(pos2(pic.left(), pic.bottom() - height), pic.max);
    let corners = ui.visuals().widgets.inactive.corner_radius;
    let painter = ui.painter_at(pic);
    painter.rect_filled(band, egui::CornerRadius { nw: 0, ne: 0, ..corners }, p.panel.gamma_multiply(0.85));
    let font = egui::FontId::proportional((height - 5.5).clamp(9.5, 10.5));
    let words = widgets::elided_galley(ui, RichText::new(past_tag(name)).font(font).color(p.ink), band.width() - 8.0);
    widgets::paint_row_text(&painter, words, band.left() + 4.0, band.center().y, p.ink);
}

/// A name without the tag in brackets it starts with ("[BODY] Legacy" as
/// "Legacy"); one that is nothing else stays whole.
fn past_tag(name: &str) -> &str {
    let rest = name
        .trim_start()
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
        .map_or("", |(_, rest)| rest.trim_start_matches(|c: char| !c.is_alphanumeric()));
    if rest.is_empty() { name } else { rest }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_says_the_name_past_its_tag() {
        assert_eq!(past_tag("[BODY] Mesh Body"), "Mesh Body");
        assert_eq!(past_tag("[shop] - Lila Top"), "Lila Top");
        assert_eq!(past_tag("[BODY]"), "[BODY]");
        assert_eq!(past_tag("Lila Top [M]"), "Lila Top [M]");
        assert_eq!(past_tag("[Lila Top"), "[Lila Top");
    }

    /// The height a column's places and the gaps between them take.
    fn end(heights: &[f32]) -> f32 {
        heights.iter().sum::<f32>() + gaps(heights.len())
    }

    #[test]
    fn a_narrow_board_keeps_its_width_for_the_two_columns() {
        for width in [350.0, 535.0, 900.0] {
            let c = Columns::across(width);
            assert_eq!(c.middle, 0.0, "no middle at {width}");
            assert!((2.0 * c.column + GAP - width).abs() < 0.01);
            assert!((c.right() + c.column - width).abs() < 0.01, "the right column ends with the board");
        }
    }

    #[test]
    fn a_wide_board_gives_the_middle_a_quarter_of_its_width() {
        for width in [901.0, 1080.0, 1280.0] {
            let c = Columns::across(width);
            assert!(c.middle >= MIDDLE_MIN, "at least {MIDDLE_MIN} at {width}");
            assert!((c.middle - (width * MIDDLE_SHARE).max(MIDDLE_MIN)).abs() < 0.01);
            assert!((c.right() + c.column - width).abs() < 0.01, "the right column ends with the board");
            assert!(c.middle_left() >= c.column + GAP - 0.01, "the middle clears the left column");
            assert!(c.middle_left() + c.middle + GAP <= c.right() + 0.01, "and the right one");
        }
        assert_eq!(Columns::across(4000.0).middle, MIDDLE_MAX);
    }

    #[test]
    fn empty_places_stay_compact_and_the_full_ones_fill_the_column() {
        let needs = [need(2, 380.0), need(0, 380.0), need(6, 380.0), need(0, 380.0)];
        let h = fit(&needs, 800.0).expect("room for all");
        assert_eq!(h[1], EMPTY);
        assert_eq!(h[3], EMPTY);
        assert!(h[2] > h[0], "more pieces, more room: {h:?}");
        assert!((end(&h) - 800.0).abs() < 0.01, "the column is filled: {h:?}");
    }

    #[test]
    fn a_squeezed_column_shares_the_room_and_keeps_every_place_in_sight() {
        let needs = [need(18, 263.0), need(1, 263.0), need(1, 263.0), need(8, 263.0)];
        let h = fit(&needs, 560.0).expect("the least heights fit");
        assert!(h.iter().all(|h| *h >= LEAST), "{h:?}");
        assert!(h[0] > h[3] && h[3] > h[1], "by what each holds: {h:?}");
        assert!((end(&h) - 560.0).abs() < 0.01);
    }

    #[test]
    fn a_column_without_pieces_shares_its_room_alike() {
        let needs = [need(0, 300.0); 4];
        let h = fit(&needs, 560.0).expect("room for all");
        assert!(h.iter().all(|height| (height - h[0]).abs() < 0.01 && *height > EMPTY), "{h:?}");
        assert!((end(&h) - 560.0).abs() < 0.01, "{h:?}");
    }

    #[test]
    fn a_tall_column_gives_no_place_more_than_its_pictures_use_before_the_others() {
        let shut = |spot: Place, count: usize| need_of(&Spot::Place(spot), count, 330.0, 0.0);
        let needs = [shut(Place::Hair, 1), shut(Place::Top, 0), shut(Place::Underwear, 0)];
        // room for the hair at its most and the two empty ones as they are
        let most = needs[0].most + EMPTY + SLIM + gaps(3);
        let h = fit(&needs, most).expect("room for all");
        assert!((h[0] - needs[0].most).abs() < 0.1, "{h:?}");
        assert_eq!((h[1], h[2]), (EMPTY, SLIM));
        // a little more: the slim one opens first
        let h = fit(&needs, most + 20.0).expect("room for all");
        assert!((h[2] - SLIM - 20.0).abs() < 0.1 && h[1] == EMPTY, "{h:?}");
        // plenty: every place alike
        let h = fit(&needs, most + (EMPTY - SLIM) + 90.0).expect("room for all");
        assert!((h[0] - needs[0].most - 30.0).abs() < 0.1, "{h:?}");
        assert!((h[1] - EMPTY - 30.0).abs() < 0.1 && (h[2] - h[1]).abs() < 0.1, "{h:?}");
        assert!((end(&h) - most - (EMPTY - SLIM) - 90.0).abs() < 0.1, "{h:?}");
    }

    #[test]
    fn a_crowded_place_asks_no_more_than_its_rows() {
        let asked = |count| (need(count, 380.0).want, need(count, 380.0).rows);
        assert_eq!(asked(40), asked(100));
        assert!(need(2, 380.0).want < need(12, 380.0).want);
        assert_eq!(need(1, 380.0).least, LEAST);
    }

    #[test]
    fn the_board_scrolls_when_even_the_least_heights_do_not_fit() {
        let left: Vec<Need> = (0..6).map(|_| need(3, 200.0)).collect();
        let right = [need(1, 200.0), need(0, 200.0)];
        assert!(fit(&left, 400.0).is_none());
        let ([l, r], total) = heights(&left, &right, 400.0);
        assert!(total > 400.0, "taller than the board: {total}");
        assert!((total - least(&left)).abs() < 0.01, "no further than it must: {total}");
        assert!(l.iter().all(|h| (*h - LEAST).abs() < 0.01), "{l:?}");
        assert!((end(&l) - total).abs() < 0.01);
        assert!((end(&r) - total).abs() < 0.01, "the shorter column ends with the other");
        assert!(r[1] >= EMPTY, "{r:?}");
    }

    #[test]
    fn the_board_does_not_scroll_when_both_columns_fit() {
        let left = [need(1, 300.0); 5];
        let right = [need(0, 300.0), need(2, 300.0), need(0, 300.0), need(4, 300.0)];
        let ([l, r], total) = heights(&left, &right, 560.0);
        assert_eq!(total, 560.0);
        assert!((end(&l) - 560.0).abs() < 0.01);
        assert!((end(&r) - 560.0).abs() < 0.01);
    }

    /// The needs of the fixed places of a column, holding `counts` pieces.
    fn column(places: [Place; 5], counts: [usize; 5], width: f32, open: f32) -> Vec<Need> {
        places
            .into_iter()
            .zip(counts)
            .map(|(place, count)| need_of(&Spot::Place(place), count, width, open))
            .collect()
    }

    #[test]
    fn empty_underwear_and_stockings_are_a_slim_row_until_something_is_carried() {
        for place in [Place::Underwear, Place::Stockings] {
            let spot = Spot::Place(place);
            assert_eq!(need_of(&spot, 0, 300.0, 0.0).want, SLIM);
            let open = need_of(&spot, 0, 300.0, 1.0);
            assert_eq!((open.least, open.want), (SLIM, EMPTY), "opens where there is room");
            assert_eq!(need_of(&spot, 2, 300.0, 0.0), need(2, 300.0), "holding something, a place like any");
        }
        assert_eq!(need_of(&Spot::Place(Place::Shoes), 0, 300.0, 0.0), need(0, 300.0));
        assert_eq!(need_of(&Spot::Own("own".to_string()), 0, 300.0, 0.0), need(0, 300.0));
    }

    /// The board's height and a column's width at the least window
    /// (980 × 560), a small one (1170 × 700) and a large one (1915 × 1000).
    const BOARDS: [(f32, f32); 3] = [(420.0, 263.0), (560.0, 290.0), (860.0, 380.0)];

    #[test]
    fn five_places_a_column_are_readable_at_every_window() {
        for (height, width) in BOARDS {
            for open in [0.0, 1.0] {
                // a dressed look: no combo, underwear or stockings
                let left = column(Place::LEFT, [2, 1, 1, 0, 0], width, open);
                let right = column(Place::RIGHT, [8, 1, 0, 3, 6], width, open);
                let ([l, r], total) = heights(&left, &right, height);
                assert_eq!(total, height, "no scrolling at {height}, open {open}");
                for (h, need) in l.iter().chain(&r).zip(left.iter().chain(&right)) {
                    assert!(*h >= need.least - 0.01, "{h} under {need:?}");
                }
                assert!((end(&l) - height).abs() < 0.01 && (end(&r) - height).abs() < 0.01);
            }
        }
        // all ten filled: only the least window scrolls, by less than a place
        for (height, width) in BOARDS {
            let left = column(Place::LEFT, [2, 1, 1, 1, 2], width, 0.0);
            let right = column(Place::RIGHT, [8, 1, 1, 3, 6], width, 0.0);
            let (_, total) = heights(&left, &right, height);
            assert!(total - height < LEAST / 2.0, "{total} on {height}");
            assert!(height < 500.0 || total == height, "{total} on {height}");
        }
    }

    /// A text as wide as its letters: one point each.
    fn letters(text: &str) -> f32 {
        text.chars().count() as f32
    }

    #[test]
    fn a_word_too_long_for_its_row_stays_whole() {
        assert_eq!(word_rows("Lederjacke", 6.0, 2, letters), ["Lederjacke"]);
        // never "LEDERJACK" over "E": the next word starts the next row
        assert_eq!(word_rows("LEDERJACKE schwarz", 6.0, 2, letters), ["LEDERJACKE", "schwarz"]);
    }

    #[test]
    fn names_break_between_words_and_the_last_row_takes_the_rest() {
        assert_eq!(
            word_rows("Red Leather Jacket Long", 11.0, 2, letters),
            ["Red Leather", "Jacket Long"]
        );
        assert_eq!(
            word_rows("Red Leather Jacket Long", 11.0, 3, letters),
            ["Red Leather", "Jacket Long"],
            "no row more than the words need"
        );
        assert_eq!(word_rows("a b c d", 1.0, 2, letters), ["a", "b c d"]);
        assert_eq!(word_rows("  Red   Shoes ", 20.0, 1, letters), ["Red Shoes"]);
    }

    #[test]
    fn no_rows_for_no_words_or_no_lines() {
        assert!(word_rows("", 50.0, 2, letters).is_empty());
        assert!(word_rows("   ", 50.0, 2, letters).is_empty());
        assert!(word_rows("Red Shoes", 50.0, 0, letters).is_empty());
    }

    #[test]
    fn a_low_wide_tile_puts_the_names_beside_the_pictures() {
        // Shoes or Jewelry at the window's opening size: one or two pieces
        // in a tile far wider than tall
        assert_eq!(
            beside(347.0, 75.0, 1, 75.0),
            Some(Beside {
                side: 75.0,
                cols: 1,
                rows: 1
            })
        );
        assert_eq!(
            beside(347.0, 75.0, 2, 75.0),
            Some(Beside {
                side: 75.0,
                cols: 2,
                rows: 1
            })
        );
        assert_eq!(
            beside(252.0, 52.0, 2, 52.0),
            Some(Beside {
                side: 52.0,
                cols: 2,
                rows: 1
            })
        );
        // a narrower tile shrinks the picture to leave its name the room
        assert_eq!(
            beside(120.0, 75.0, 1, 75.0),
            Some(Beside {
                side: 56.0,
                cols: 1,
                rows: 1
            })
        );
    }

    #[test]
    fn the_grid_stays_when_names_beside_do_not_fit() {
        assert_eq!(beside(347.0, 75.0, 0, 75.0), None, "nothing to lay out");
        assert_eq!(beside(100.0, 75.0, 1, 75.0), None, "the picture would go below THUMB");
        assert_eq!(beside(347.0, 75.0, 6, 54.0), None, "too many pieces for the width");
        assert_eq!(beside(347.0, 75.0, 3, 75.0), None, "the pictures would shrink too far");
        assert_eq!(beside(120.0, 75.0, 1, 100.0), None, "much smaller than the grid's");
    }

    #[test]
    fn each_cell_keeps_its_picture_and_name_inside_the_tile() {
        let body = Rect::from_min_size(pos2(10.0, 40.0), Vec2::new(347.0, 75.0));
        for count in 1..=2 {
            let b = beside(body.width(), body.height(), count, body.height()).expect("a layout beside");
            for i in 0..count {
                let (pic, text) = b.cell(body, i);
                assert_eq!(pic.width(), b.side);
                assert_eq!(pic.height(), b.side);
                assert!(body.expand(0.01).contains_rect(pic), "{pic:?} in {body:?}");
                assert!(body.expand(0.01).contains_rect(text), "{text:?} in {body:?}");
                assert!(text.left() >= pic.right() + TEXT_GAP - 0.01);
                assert!(text.width() >= NAME_ROOM - 1.0, "room for the name: {text:?}");
            }
        }
        let b = beside(120.0, 75.0, 1, 75.0).expect("a layout beside");
        let (_, text) = b.cell(Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(120.0, 75.0)), 0);
        assert!(text.width() >= NAME_ROOM - 1.0, "{text:?}");
    }

    #[test]
    fn the_body_and_the_lockable_places_keep_room_at_the_header_end() {
        assert_eq!(header_reserve(&Spot::Place(Place::Body)), HEADER_SLOT);
        // the Shuffle's lock and the lock to add
        assert_eq!(header_reserve(&Spot::Place(Place::Hair)), 2.0 * HEADER_SLOT);
        assert_eq!(header_reserve(&Spot::Place(Place::Shoes)), 2.0 * HEADER_SLOT);
        // the lock to add alone: the Shuffle leaves these be
        assert_eq!(header_reserve(&Spot::Place(Place::Underwear)), HEADER_SLOT);
        assert_eq!(header_reserve(&Spot::Place(Place::Stockings)), HEADER_SLOT);
        assert_eq!(header_reserve(&Spot::Place(Place::Jewelry)), 0.0);
        assert_eq!(header_reserve(&Spot::Own("own".to_string())), 0.0);
        let header = Rect::from_min_size(pos2(8.0, 6.0), Vec2::new(300.0, 18.0));
        assert!((open_area(header, HEADER_SLOT).right() - (header.right() - HEADER_SLOT)).abs() < 0.01);
    }

    #[test]
    fn a_small_placeholder_always_carries_its_name() {
        assert!(wants_band(false, false, 50.0), "no picture, no brand: the band names it");
        assert!(!wants_band(false, false, BRAND_FROM), "the placeholder writes its brand");
        assert!(!wants_band(true, false, 50.0), "a picture speaks for itself");
        assert!(wants_band(true, true, 200.0), "under the pointer");
    }
}
