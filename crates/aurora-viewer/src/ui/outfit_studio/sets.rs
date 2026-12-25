//! "Goes with it", a section of the Studio's side panel: the other pieces
//! of the product (`world::outfit_studio::sets`) of the item the Studio
//! last put on or that was dropped on the look, or of the board thumbnail
//! the pointer rests on. The pieces are pictures in a grid as wide as the
//! column, two or three a row, their names on hover, one for each product
//! card as in the wardrobe (`variants::folded`) and none for the versions
//! of the item's own card, which its panel lists: a click wears one as its
//! card does, a drag carries it onto a place, the right button opens the
//! item's menu; "Wear the whole set" puts the item's own folder on beside
//! the outfit, one version of each product card in it (the one the card
//! starts on, `model::sets::wearing`), unpack boxes left out, in one change
//! that one Undo takes back; then the pick panel of the first card that
//! asks (a size to pick) opens. Alone in the panel's tab the pictures take
//! the height left (`alone`); opened large over the look (`large`, drawn by
//! `side_big`) they grow and carry their names under them. Aurora's own.

use super::*;
use crate::world::outfit_studio::variants::Groups;
use std::time::Duration;

/// The least side of a piece's picture: a column of about 200 points
/// holds three a row, a narrower one two.
const PIECE_MIN: f32 = 60.0;
/// At most this many pieces a row: a wider column gets bigger pictures.
const PER_ROW: usize = 3;
const GAP: f32 = 6.0;
/// The share of the height left that the pictures take in the stacked
/// panel before they scroll, so that the history under them keeps its room.
pub(super) const SHARE: f32 = 0.4;
/// At most this many pictures, the item's own folder first.
const MOST: usize = 40;
/// The largest side of a picture in the large view, as many to a row as
/// keeps every one under it, and the room between two.
const LARGE_MAX: f32 = 160.0;
const LARGE_GAP: f32 = 10.0;
/// The rows of a name under a large picture: a whole item name.
const LARGE_LINES: usize = 3;
/// Between a large picture and its name.
const LARGE_UNDER: f32 = 3.0;
/// How long the pointer rests on a board thumbnail before the section
/// follows it: a pointer crossing the board on its way here changes
/// nothing.
const REST: f64 = 0.35;

/// What the section follows.
#[derive(Default)]
pub(super) struct GoesWith {
    /// The item whose pieces are shown.
    subject: Option<Uuid>,
    /// The item the last change put on or that was dropped (`act`).
    followed: Option<Uuid>,
    /// The board thumbnail under the pointer this frame (`board_thumb`).
    hovered: Option<Uuid>,
    /// The board thumbnail the pointer rests on, since when, and whether
    /// the rest was long enough already.
    resting: Option<(Uuid, f64, bool)>,
    cache: model::sets::Cache,
    /// The pictures shown for an item (`pieces_of`).
    shown: Option<Shown>,
    /// What "Wear the whole set" puts on for the subject (`Planned`).
    planned: Option<Planned>,
}

/// The pieces of an item with one picture a card (`pieces_of`), kept while
/// the pieces, the cards, the Studio's data and the worn outfit stay the same.
struct Shown {
    /// The item, the data's revision, the worn items added up.
    key: (Uuid, u64, u128),
    pieces: Arc<Vec<model::sets::Group>>,
    cards: Arc<Groups>,
    groups: Arc<Vec<model::sets::Group>>,
}

/// The subject's own folder by the product cards its pieces are on
/// (`model::sets::whole`), kept while the subject, the inventory, the
/// Studio's data, its cards and its boxes stay the same: reading the pieces for
/// unpack boxes is not a thing for every frame.
#[derive(Clone)]
struct Planned {
    /// The subject, the inventory's generation, the data's revision.
    key: (Uuid, u64, u64),
    boxes: Arc<model::unpack::Index>,
    cards: Arc<Groups>,
    whole: model::sets::Whole,
}

impl GoesWith {
    /// The item a change put on, or that was dropped on the look.
    pub(super) fn follow(&mut self, item: Uuid) {
        self.followed = Some(item);
    }

    /// The pointer is on a board thumbnail this frame.
    pub(super) fn hover(&mut self, item: Uuid) {
        self.hovered = Some(item);
    }

    /// The board thumbnail the pointer has just rested on for `REST`, once
    /// per rest.
    fn rested(&mut self, ctx: &egui::Context, now: f64) -> Option<Uuid> {
        let Some(item) = self.hovered.take() else {
            self.resting = None;
            return None;
        };
        match self.resting {
            Some((rested, _, true)) if rested == item => None,
            Some((rested, since, false)) if rested == item => {
                let waited = now - since;
                if waited >= REST {
                    self.resting = Some((item, since, true));
                    Some(item)
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(REST - waited));
                    None
                }
            }
            _ => {
                self.resting = Some((item, now, false));
                ctx.request_repaint_after(Duration::from_secs_f64(REST));
                None
            }
        }
    }
}

/// Takes the item the last change put on, or the thumbnail the pointer
/// rested on, as the subject: once a frame, before any section draws, so
/// that the tabs and the rail count its pieces too. A thumbnail stays the
/// subject once the pointer moves on, so that its pieces can be clicked; an
/// item with no pieces leaves the subject as it is.
pub(super) fn update(ui: &egui::Ui, view: &View, st: &mut State) {
    let now = ui.input(|i| i.time);
    let rested = st.goes_with.rested(ui.ctx(), now);
    let followed = st.goes_with.followed.take();
    if let Some(item) = followed.or(rested)
        && st.goes_with.subject != Some(item)
        && !pieces_of(view, st, item).is_empty()
    {
        st.goes_with.subject = Some(item);
    }
}

/// What goes with `item` as the section shows it, by folder: one picture
/// for each product card (`variants::folded`), by the version worn or made
/// for the worn body, and none for the card of `item` itself, whose other
/// versions, extras and alpha its panel offers.
fn pieces_of(view: &View, st: &mut State, item: Uuid) -> Arc<Vec<model::sets::Group>> {
    let pieces = st.goes_with.cache.get(view.inv(), &view.boxes(), item);
    let cards = super::variants::groups(view);
    let worn = view.worn_set.iter().fold(0_u128, |sum, id| sum.wrapping_add(id.as_u128()));
    let key = (item, view.world.outfit_studio.revision(), worn);
    if let Some(shown) = &st.goes_with.shown
        && shown.key == key
        && Arc::ptr_eq(&shown.pieces, &pieces)
        && Arc::ptr_eq(&shown.cards, &cards)
    {
        return shown.groups.clone();
    }
    let own = super::variants::card_of(view, item);
    let all: Vec<Uuid> = pieces.iter().flat_map(|g| g.items.iter().copied()).collect();
    let kept: Vec<Uuid> = super::variants::folded(view, st, all, false, false)
        .into_iter()
        .filter(|id| own.is_none() || super::variants::card_of(view, *id) != own)
        .take(MOST)
        .collect();
    let groups = pieces
        .iter()
        .map(|g| model::sets::Group {
            name: g.name.clone(),
            items: kept.iter().copied().filter(|id| g.items.contains(id)).collect(),
            own: g.own,
        })
        .filter(|g| !g.items.is_empty())
        .collect();
    let groups = Arc::new(groups);
    st.goes_with.shown = Some(Shown {
        key,
        pieces,
        cards,
        groups: Arc::clone(&groups),
    });
    groups
}

/// The subject and the pieces that go with it, by folder; none while it
/// has none.
pub(super) fn shown(view: &View, st: &mut State) -> Option<(Uuid, Arc<Vec<model::sets::Group>>)> {
    let subject = st.goes_with.subject.filter(|id| view.inv().items.contains_key(id))?;
    let groups = pieces_of(view, st, subject);
    (!groups.is_empty()).then_some((subject, groups))
}

/// The section, under the HUDs; nothing at all while the subject has no
/// pieces.
pub(super) fn section(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let Some((subject, groups)) = shown(view, st) else {
        return;
    };
    ui.add_space(side::APART);
    let count = groups.iter().map(|g| g.items.len()).sum();
    let section = side::Section::GoesWith;
    if side::header(ui, p, st, section, count, &mut |_, _| {}) && !side::is_large(ui, p, st, section) {
        rows(ui, p, view, st, out, subject, &groups, Form::Stacked);
    }
}

/// The section alone in the side panel's tab, with the height left; a line
/// says how to fill it while no item has pieces to show.
pub(super) fn alone(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    match shown(view, st) {
        Some((subject, groups)) => rows(ui, p, view, st, out, subject, &groups, Form::Alone),
        None => side::note(ui, p, aurora_i18n::tr!("outfit-studio-set-empty")),
    }
}

/// The section opened large over the look; false while there is nothing to
/// show.
pub(super) fn large(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) -> bool {
    let Some((subject, groups)) = shown(view, st) else {
        return false;
    };
    rows(ui, p, view, st, out, subject, &groups, Form::Large);
    true
}

/// Where the pieces are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// Among the panel's other sections.
    Stacked,
    /// Alone in the panel, with its height.
    Alone,
    /// Over the look.
    Large,
}

/// Whose pieces they are, their pictures by folder in what `form` leaves
/// them of the height, and "Wear the whole set".
#[allow(clippy::too_many_arguments)]
fn rows(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    subject: Uuid,
    groups: &[model::sets::Group],
    form: Form,
) {
    let (whose, folder) = if form == Form::Large { (13.0, 12.0) } else { (11.5, 11.0) };
    let name = super::variants::card_name(view, subject);
    let width = ui.available_width().max(40.0);
    ui.add(widgets::elided_label(ui, RichText::new(&name).size(whose).color(p.muted), width))
        .on_hover_text(format!("{name}\n{}", aurora_i18n::tr!("outfit-studio-set-tip")));
    ui.add_space(2.0);
    let height = match form {
        Form::Stacked => ui.available_height() * SHARE,
        // the button under them keeps its room
        Form::Alone | Form::Large => ui.available_height() - side::BUTTON - ui.spacing().item_spacing.y,
    };
    let several = groups.len() > 1;
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_set")
        .max_height(height.max(PIECE_MIN))
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for group in groups {
                if several {
                    let width = ui.available_width().max(40.0);
                    let color = if group.own { p.ink } else { p.muted };
                    ui.add(widgets::elided_label(
                        ui,
                        RichText::new(&group.name).size(folder).color(color),
                        width,
                    ))
                    .on_hover_text(&group.name);
                }
                pieces(ui, p, view, st, out, &group.items, form == Form::Large);
                ui.add_space(4.0);
            }
        });
    // the folder's own pieces, those of the pictures' cards all counted
    let pieces = st.goes_with.cache.get(view.inv(), &view.boxes(), subject);
    let Some(planned) = planned(view, st, subject, &pieces) else {
        return;
    };
    // done once each card has a version on and each loose piece is worn
    let missing = !model::sets::complete(&planned.whole, planned.cards.all(), view.worn_set);
    // as wide as the column; its words' own width under the large pictures
    let width = if form == Form::Large { 0.0 } else { ui.available_width() };
    let resp = widgets::action_button_if(
        ui,
        p,
        "shirt-filled",
        aurora_i18n::tr!("outfit-studio-set-wear-all"),
        widgets::ActionKind::Flat,
        Vec2::new(width, side::BUTTON),
        missing && !view.busy,
    );
    let anchor = resp.rect;
    if resp.on_hover_text(aurora_i18n::tr!("outfit-studio-set-wear-cards-tip")).clicked() {
        wear_set(ui.ctx(), view, out, &planned, anchor);
    }
}

/// What "Wear the whole set" puts on for `subject`, from the pieces of its
/// own folder (`groups`), the subject itself included when it is a piece,
/// boxes left out, unpacked or not (`model::unpack::Index::any_box`); none when that
/// leaves nothing. Planned again only once the subject, the inventory, the data or
/// the cards changed.
fn planned(view: &View, st: &mut State, subject: Uuid, groups: &[model::sets::Group]) -> Option<Planned> {
    let cards = view.world.outfit_studio.variants(view.inv());
    let boxes = view.boxes();
    let key = (subject, view.inv().generation, view.world.outfit_studio.revision());
    if let Some(planned) = &st.goes_with.planned
        && planned.key == key
        && Arc::ptr_eq(&planned.cards, &cards)
        && Arc::ptr_eq(&planned.boxes, &boxes)
    {
        return (!planned.whole.is_empty()).then(|| planned.clone());
    }
    let mut set: Vec<Uuid> = groups.iter().filter(|g| g.own).flat_map(|g| g.items.iter().copied()).collect();
    if !set.is_empty() && view.info(subject).is_some_and(|it| model::sets::is_piece(&it)) {
        set.insert(0, subject);
    }
    let inv = view.inv();
    set.retain(|id| !inv.items.get(id).is_some_and(|it| boxes.any_box(view.data, it)));
    let whole = model::sets::whole(&set, |id| card_at(&cards, id));
    let planned = Planned { key, boxes, cards, whole };
    st.goes_with.planned = Some(planned.clone());
    (!planned.whole.is_empty()).then_some(planned)
}

/// Where the card `id` goes with stands in `Groups::all`.
fn card_at(cards: &Groups, id: Uuid) -> Option<usize> {
    let card = cards.card_of(id)?;
    cards.all().iter().position(|g| std::ptr::eq(g, card))
}

/// How many pieces a row of a column `width` wide holds, and their side:
/// three from `PIECE_MIN` up, two below, never more than `PER_ROW`, the
/// row filled from edge to edge.
fn grid(width: f32) -> (usize, f32) {
    let fit = ((width + GAP) / (PIECE_MIN + GAP)).floor() as usize;
    let per_row = fit.clamp(2, PER_ROW);
    let side = ((width - GAP * (per_row - 1) as f32) / per_row as f32).max(1.0);
    (per_row, side)
}

/// The side of a picture in a column `width` wide: the least height that
/// shows a row of them.
pub(super) fn picture(width: f32) -> f32 {
    grid(width).1
}

/// `grid` in the large view: the fewest to a row that keep every picture
/// at most `LARGE_MAX`, the row filled from edge to edge.
fn large_grid(width: f32) -> (usize, f32) {
    let per_row = ((width + LARGE_GAP) / (LARGE_MAX + LARGE_GAP)).ceil().max(1.0) as usize;
    let side = ((width - LARGE_GAP * (per_row - 1) as f32) / per_row as f32).max(1.0);
    (per_row, side)
}

/// The pictures of one group, in rows that fill the width; `large`: their
/// names under them.
fn pieces(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, items: &[Uuid], large: bool) {
    if items.is_empty() {
        return;
    }
    let width = ui.available_width();
    let ((per_row, side), gap) = if large {
        (large_grid(width), LARGE_GAP)
    } else {
        (grid(width), GAP)
    };
    let under = if large {
        let line = ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(tile_grid::NAME_SIZE)));
        LARGE_UNDER + LARGE_LINES as f32 * line
    } else {
        0.0
    };
    let step = Vec2::new(side + gap, side + under + gap);
    let rows = items.len().div_ceil(per_row);
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, rows as f32 * step.y - gap), Sense::hover());
    for (i, id) in items.iter().enumerate() {
        let at = area.min + Vec2::new((i % per_row) as f32 * step.x, (i / per_row) as f32 * step.y);
        let rect = Rect::from_min_size(at, Vec2::splat(side));
        // a row scrolled out of sight is not drawn
        if ui.is_rect_visible(Rect::from_min_size(at, Vec2::new(side, side + under))) {
            piece(ui, p, view, st, out, rect, *id, large);
        }
    }
}

/// One piece: its picture (or the placeholder of an item without one) with
/// the badges of the wardrobe's cards (`cards::badges`: worn, HUD…), an
/// accent ring when it is on, its name over its foot under the pointer (and
/// always on a small placeholder, `board_layout::wants_band`), under the
/// picture when it is `large`; worn by a click as its card is in the
/// wardrobe (`variants::wear_row`), an item on no card on its place (Shift
/// keeps what the place holds), carried by a drag, its menu on the right
/// button.
#[allow(clippy::too_many_arguments)]
fn piece(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect, id: Uuid, large: bool) {
    let resp = ui.interact(
        rect,
        egui::Id::unique(("outfit_studio_set_piece", id, large)),
        Sense::click_and_drag(),
    );
    let worn = view.worn_set.contains(&id);
    let name = super::variants::card_name(view, id);
    let radius = ui.visuals().widgets.inactive.corner_radius;
    let pictured = board_layout::paint_piece(ui, p, view, st, rect, id, &name);
    cards::badges(ui, p, view, id, rect);
    if large {
        board_layout::name_under(ui.painter(), p, rect, rect.width(), &name, LARGE_LINES);
    }
    if !large && board_layout::wants_band(pictured, resp.hovered(), rect.width()) {
        board_layout::name_band(ui, p, rect, &name);
    } else if pictured {
        extra_icons::corner(ui, p, view, id, rect, false);
    }
    let painter = ui.painter_at(rect.expand(1.0));
    if worn {
        painter.rect_stroke(rect, radius, egui::Stroke::new(2.0, p.violet), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
    }
    let tip = if worn {
        aurora_i18n::tr!("outfit-studio-worn-tip")
    } else {
        super::clash::card_tip(view)
    };
    let resp = resp.on_hover_text(format!("{name}\n{tip}"));
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Item(id),
                from_board: false,
            },
        );
    }
    if resp.clicked() {
        let add = ui.input(|i| i.modifiers.shift);
        // a card worn already opens its panel, to change its version
        if !super::variants::wear_row(ui.ctx(), view, out, id, add)
            && !worn
            && let Some(spot) = view.spot(id)
        {
            act(view, out, Carried::Item(id), Some(spot), add);
        }
    }
    item_menu(&resp, p, view, st, out, id);
}

/// Puts the set on beside the outfit (`Worn::wear_set`), as one change
/// kept in the history so that one Undo takes it all back: the version
/// each card without one on starts on for the worn body
/// (`model::sets::wearing`, `variants::start`, `variants::wear_items`) and
/// the loose pieces; then the pick panel of the first card that asks opens
/// under the button (`variants::open_for`), and the line under the board
/// says which card waits for a pick.
fn wear_set(ctx: &egui::Context, view: &View, out: &mut Out, planned: &Planned, anchor: Rect) {
    let worn: Vec<ItemInfo> = view.worn.iter().filter_map(|w| view.info(w.item)).collect();
    let body = model::fit::worn_shape(&worn);
    let inv = view.inv();
    let all = planned.cards.all();
    let plan = model::sets::wearing(
        &planned.whole,
        all,
        view.worn_set,
        |group| model::variants::start(inv, view.data, group, &body),
        |group, choice| model::variants::wear_items(group, choice, &body),
    );
    let asks = plan.asks.and_then(|at| all.get(at));
    let pick = asks.map(|group| {
        let name = group
            .title
            .clone()
            .or_else(|| group.members.first().map(|id| view.name(*id)))
            .unwrap_or_default();
        aurora_i18n::tr!("outfit-studio-set-pick", name = name)
    });
    if !plan.items.is_empty() {
        let coming: Vec<Uuid> = plan.items.iter().copied().filter(|id| !view.worn_set.contains(id)).collect();
        let label = view.names(&coming);
        match view.worn_board().wear_set(&plan.items, Some(planned.cards.as_ref())) {
            Ok(mut change) => {
                along::complete(view, &mut change, &plan.items);
                let mut text = change_text(view, &change, &label, false);
                if let Some(pick) = &pick {
                    text.push(' ');
                    text.push_str(pick);
                }
                out.edits.extend(along::put_on(view, &change, &plan.items));
                if let Some(action) = studio_inv::board_action(&change) {
                    out.requests.push(Request::Change { action, label });
                }
                out.message = Some((text, false));
            }
            Err(refusal) => {
                out.message = Some((refusal_text(&label, refusal), true));
                return;
            }
        }
    } else if let Some(pick) = pick {
        out.message = Some((pick, false));
    }
    if let Some(first) = asks.and_then(|group| group.members.first()) {
        super::variants::open_for(ctx, *first, anchor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pieces_fill_the_column_two_or_three_a_row() {
        // the side panel's usual width: three a row
        let (n, side) = grid(210.0);
        assert_eq!(n, 3);
        assert!((side - 66.0).abs() < 0.01, "{side}");
        // narrower: two, bigger
        let (n, side) = grid(180.0);
        assert_eq!(n, 2);
        assert!((side - 87.0).abs() < 0.01, "{side}");
        // a wide column keeps three, each bigger, never a fourth
        let (n, side) = grid(400.0);
        assert_eq!(n, 3);
        assert!(side > 120.0, "{side}");
        // a very narrow column still shows two a row
        assert_eq!(grid(90.0).0, 2);
        // every row spans the width exactly
        for width in [90.0_f32, 126.0, 180.0, 210.0, 260.0, 400.0] {
            let (n, side) = grid(width);
            let used = n as f32 * side + (n - 1) as f32 * GAP;
            assert!((used - width).abs() < 0.01, "{width}: {used}");
        }
    }
    #[test]
    fn the_large_pictures_fill_the_row_and_never_pass_the_largest() {
        // the look at the least window, as the window opens, and maximised,
        // less the large view's margins
        for (width, per_row) in [(518.0_f32, 4), (560.0, 4), (1000.0, 6)] {
            let (n, side) = large_grid(width);
            assert_eq!(n, per_row, "{width}");
            assert!(side > 1.5 * PIECE_MIN, "{width}: {side}");
        }
        for step in 0..260u16 {
            let width = 200.0 + f32::from(step) * 5.0;
            let (n, side) = large_grid(width);
            assert!(side <= LARGE_MAX + 0.01, "{width}: {side}");
            let used = n as f32 * side + (n - 1) as f32 * LARGE_GAP;
            assert!((used - width).abs() < 0.01, "{width}: {used}");
        }
    }
}
