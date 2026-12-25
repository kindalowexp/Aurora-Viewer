//! Where a carried card goes, shown while it is carried (Outfit Studio,
//! Aurora's own). A card, a saved look, the wardrobe's selection or items
//! from the inventory window are planned through the board's planner
//! (`plan`, the rules `act` wears with, so what shows is what happens), and
//! the plan shows from the first moment of the drag: the place an item lands
//! on by itself, or the whole board for a look or a selection, is outlined
//! softly; the place under the pointer lights up, or turns red with the
//! reason in a pill; the picture under the pointer says in a few words what
//! letting go does ("Put on Top", "Replaces Boots", "Add to Top" while it
//! adds). What it would take off besides the swap of its place (the head a
//! body piece knocks off its point, the top a dress takes off) shows in the
//! warning colour before it happens (`clash`); the alpha and the HUD that
//! come off along with a replaced card are named in a last, quiet line
//! (`along`). A worn piece carried from the board turns the wardrobe into a
//! Take off zone. The plans are kept for the next frames of the drag while
//! nothing they read changes.

use super::*;

/// The side of the picture under the pointer.
const GHOST: f32 = 64.0;
/// The most the two lines beside the ghost's picture take.
const GHOST_TEXT: f32 = 200.0;
/// The most the ghost's warning line takes (`clash`): it names pieces and
/// a point, and says what the user may not see coming.
const WARN_TEXT: f32 = 300.0;
/// The side of the Take off zone's icon.
const ZONE_ICON: f32 = 44.0;
/// Where a place's pictures start under its header: the refusal pill sits
/// there, inside the place, out of the way of its name.
const HEADER: f32 = 28.0;
/// The refusal pill's height.
const PILL: f32 = 22.0;

/// What letting `what` go on `target` changes, through the board's planner
/// (`Worn`): `act` wears it, the places and the ghost show it while it is
/// carried, so both always agree. `target` none: a card back in the
/// wardrobe, which takes it off. `add`: Shift, turned around by Always add
/// (`clash::adds`), for a single piece and loose pieces, and the planner
/// turns it around again on a place locked to add (`board::adds_on`); a
/// look swaps. The alpha and the HUD of what it replaces come off too
/// (`along::complete`).
pub(super) fn plan(view: &View, what: &Carried, target: Option<&Spot>, add: bool) -> Result<board::Change, Refusal> {
    let board = view.worn_board();
    let body = matches!(target, Some(Spot::Place(Place::Body)));
    let (items, look) = asked(view, what);
    let mut change = match (what, target) {
        // a product's main piece takes its whole card off (`variants::taken_off`)
        (Carried::Item(id), None) => return Ok(board.take_off(&super::variants::taken_off(view, *id))),
        (Carried::Item(id), Some(Spot::Place(place))) => board.drop_item(*id, *place, add)?,
        (Carried::Item(id), Some(Spot::Own(category))) => board.drop_own(*id, category)?,
        (Carried::Look(_), _) => board.wear_look(&items, body)?,
        // loose items are pieces, each worn on its own place; dropped on
        // the body, only their body, like a look's
        (Carried::Items(_), _) if look || body => board.wear_look(&items, body)?,
        (Carried::Items(_), _) if add => board.wear_pieces(&items, true)?,
        (Carried::Items(_), _) => board.wear_items(&items)?,
    };
    along::complete(view, &mut change, &items);
    Ok(change)
}

/// The pieces `what` stands for, and whether they are a look's: an item, a
/// saved look's wearables, or items from the inventory and the selection,
/// links by their originals, where one folder among them makes them a look.
pub(super) fn asked(view: &View, what: &Carried) -> (Vec<Uuid>, bool) {
    match what {
        Carried::Item(id) => (vec![*id], false),
        Carried::Look(folder) => (studio_inv::outfit_contents(view.inv(), *folder), true),
        Carried::Items(ids) => {
            let mut items = Vec::new();
            let mut look = false;
            for id in ids {
                if view.inv().folders.contains_key(id) {
                    look = true;
                    items.extend(studio_inv::outfit_contents(view.inv(), *id));
                } else if let Some(original) = studio_inv::original(view.inv(), *id) {
                    items.push(original);
                }
            }
            (items, look)
        }
    }
}

/// What is carried over the Studio: a card, a look or the selection of the
/// Studio itself, else items and folders from the inventory window (one
/// item alone carries its original, a link its target).
pub(super) fn carried(ctx: &egui::Context, view: &View) -> Option<Carry> {
    if let Some(carry) = egui::DragAndDrop::payload::<Carry>(ctx) {
        return Some(Carry::clone(&carry));
    }
    let what = match inventory::drag::carried_ids(ctx) {
        Some(ids) if ids.len() == 1 && view.inv().items.contains_key(&ids[0]) => Carried::Item(studio_inv::original(view.inv(), ids[0])?),
        Some(ids) if !ids.is_empty() => Carried::Items(ids),
        _ => return None,
    };
    Some(Carry { what, from_board: false })
}

/// One line of the ghost: what letting go does, with its icon; red when the
/// drop is refused.
#[derive(Clone, Debug)]
pub(super) struct Line {
    pub(super) text: String,
    pub(super) icon: &'static str,
    pub(super) refused: bool,
}

/// What letting go does, before it is put in words (`line`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Says {
    Replaces(Vec<Uuid>),
    PutOn(Spot),
    /// A worn piece that only changes its place.
    MovesTo(Spot),
    /// A look or a selection that only adds.
    Pieces(usize),
    Refused(Refusal),
}

/// Whether a change does anything: puts on, takes off, or gives a piece
/// another place.
fn changes(change: &board::Change) -> bool {
    change.changes_outfit() || change.learn.is_some() || change.tag.is_some()
}

/// What a plan says: what comes off first (a swap is what matters most),
/// else where a single piece goes, else how many pieces go on. `item`: a
/// single card, which goes on `target`; a look or a selection goes on its
/// own places wherever it is let go of. Nothing when nothing changes.
fn says(item: bool, target: &Spot, planned: &Result<board::Change, Refusal>) -> Option<Says> {
    let change = match planned {
        Ok(change) => change,
        Err(refusal) => return Some(Says::Refused(*refusal)),
    };
    if !change.remove.is_empty() {
        return Some(Says::Replaces(change.remove.clone()));
    }
    if !item {
        return if change.wear.is_empty() {
            None
        } else {
            Some(Says::Pieces(change.wear.len()))
        };
    }
    if !change.wear.is_empty() {
        return Some(Says::PutOn(target.clone()));
    }
    match (&change.learn, &change.tag) {
        (Some((_, place)), _) => Some(Says::MovesTo(Spot::Place(*place))),
        (None, Some((_, category))) => Some(Says::MovesTo(Spot::Own(category.clone()))),
        (None, None) => None,
    }
}

/// The plan without the pieces that come off as a clash (`clash::Off`) and
/// the alphas and HUDs that go along with others (`Change::along`): the
/// ghost has a line of its own for each, this one names only what the place
/// swaps.
fn swapped(planned: &Result<board::Change, Refusal>, clashing: &[Uuid]) -> Result<board::Change, Refusal> {
    planned.clone().map(|mut change| {
        let along = std::mem::take(&mut change.along);
        change.remove.retain(|id| !clashing.contains(id) && !along.contains(id));
        change
    })
}

/// The ghost's line for a plan, in words; `add`: the drop adds (`clash::adds`).
fn line(view: &View, what: &Carried, target: &Spot, planned: &Result<board::Change, Refusal>, add: bool, off: &clash::Off) -> Option<Line> {
    let put = |text: String, icon: &'static str| Line {
        text,
        icon,
        refused: false,
    };
    // a single piece on a place locked to add adds, as the plan did
    let add = match (what, target) {
        (Carried::Item(_), Spot::Place(place)) => board::adds_on(view.data, add, *place),
        _ => add,
    };
    let planned = swapped(planned, &off.items);
    Some(match says(matches!(what, Carried::Item(_)), target, &planned)? {
        Says::Replaces(gone) => put(
            aurora_i18n::tr!("outfit-studio-drop-replaces", names = view.names(&gone)),
            "replace-filled",
        ),
        Says::PutOn(spot) if add => put(
            aurora_i18n::tr!("outfit-studio-drop-adds", place = view.spot_label(&spot)),
            clash::ADD_ICON,
        ),
        Says::PutOn(spot) => put(
            aurora_i18n::tr!("outfit-studio-drop-put-on", place = view.spot_label(&spot)),
            spot_icon(&spot),
        ),
        Says::MovesTo(spot) => put(
            aurora_i18n::tr!("outfit-studio-drop-moves", place = view.spot_label(&spot)),
            spot_icon(&spot),
        ),
        Says::Pieces(count) => put(aurora_i18n::tr!("outfit-studio-drop-pieces", count = count), "shirt-filled"),
        Says::Refused(refusal) => Line {
            text: short_refusal(refusal),
            icon: "ban",
            refused: true,
        },
    })
}

/// Why a drop is refused, in a few words for the pill and the ghost; the
/// line under the board says it in full once it is let go (`refusal_text`).
pub(super) fn short_refusal(refusal: Refusal) -> String {
    match refusal {
        Refusal::WrongPlace { belongs } => aurora_i18n::tr!("outfit-studio-drop-belongs", place = place_label(belongs)),
        Refusal::AlreadyOn => aurora_i18n::tr!("outfit-studio-drop-already-on").to_string(),
        Refusal::NotWearable => aurora_i18n::tr!("outfit-studio-drop-not-wearable").to_string(),
        Refusal::TooManyAttachments { limit } => aurora_i18n::tr!("outfit-studio-drop-too-many", limit = limit),
        Refusal::TooMuchClothing { limit } => aurora_i18n::tr!("outfit-studio-drop-too-much-clothing", limit = limit),
    }
}

/// What a plan of the carried thing was made from: planned again when the
/// carried thing, Shift, the inventory, the Studio's data or the worn
/// outfit changes, not on every frame of the drag.
#[derive(Clone, PartialEq, Eq)]
struct Key {
    what: Carried,
    from_board: bool,
    /// A picture of the history: the piece alone, not the card it is on.
    piece: bool,
    add: bool,
    generation: u64,
    revision: u64,
    worn: usize,
    points: usize,
}

impl Key {
    fn new(ctx: &egui::Context, view: &View, carry: &Carry, add: bool) -> Key {
        Key {
            what: carry.what.clone(),
            from_board: carry.from_board,
            piece: history::carries(ctx),
            add,
            generation: view.inv().generation,
            revision: view.world.outfit_studio.revision(),
            worn: view.worn.len(),
            points: view.points.len(),
        }
    }
}

/// Where the carried thing lands by itself, shown on the places before the
/// pointer reaches them.
pub(super) struct Landing {
    key: Key,
    /// The place a single item lands on. None for a look or a selection
    /// (the board takes them), and for a worn piece carried from the board,
    /// which goes back to the wardrobe.
    spot: Option<Spot>,
    /// A look or a selection that changes something: the whole board takes it.
    board: bool,
    /// Whether letting go there works: the accent, else red.
    ok: bool,
    /// What letting go over the board does, for the ghost.
    line: Option<Line>,
    /// The carried thing's name: an item's, a look's, a selection's first ones.
    label: String,
    /// What letting go where it lands takes off besides (`clash`), shown on
    /// the places before the pointer reaches one.
    pub(super) off: clash::Off,
    /// The slim places (`board_layout::slim`) a single item may be let go on.
    takes: Vec<Place>,
}

impl Landing {
    /// Whether the slim place `spot` takes the carried item: it opens for it.
    pub(super) fn takes(&self, spot: &Spot) -> bool {
        matches!(spot, Spot::Place(place) if self.takes.contains(place))
    }

    fn new(view: &View, carry: &Carry, add: bool, key: Key) -> Landing {
        // a card goes on whole (`variants::dropped`), under its own name; a
        // worn piece and one of the history go alone
        let label = match &carry.what {
            Carried::Item(id) if !carry.from_board && !key.piece => variants::card_name(view, *id),
            what => view.label(what),
        };
        let mut landing = Landing {
            key,
            spot: None,
            board: false,
            ok: true,
            line: None,
            label,
            off: clash::Off::default(),
            takes: Vec::new(),
        };
        let item = matches!(carry.what, Carried::Item(_));
        if item {
            let works = |place: &Place| plan(view, &carry.what, Some(&Spot::Place(*place)), add).is_ok();
            landing.takes = board_layout::SLIM_PLACES.into_iter().filter(works).collect();
        }
        if carry.from_board {
            return landing;
        }
        let target = match &carry.what {
            Carried::Item(id) => match view.spot(*id) {
                Some(spot) => spot,
                None => return landing,
            },
            // let go of between the places, as `drop_target` wears it
            _ => Spot::Place(Place::Top),
        };
        let planned = plan(view, &carry.what, Some(&target), add);
        landing.off = clash::Off::of(view, &carry.what, Some(&target), &planned);
        landing.line = line(view, &carry.what, &target, &planned, add, &landing.off);
        landing.ok = planned.is_ok();
        // a folder with nothing to wear in it lands nowhere
        let shows = match &planned {
            Ok(change) => changes(change),
            Err(_) => true,
        };
        if item {
            landing.spot = Some(target);
        } else {
            landing.board = shows;
        }
        landing
    }

    /// Outlines `rect` softly when the carried thing lands there by itself:
    /// `place` the place of a single item, none the board for a look or a
    /// selection. Red when letting go there is refused.
    pub(super) fn hint(&self, ui: &egui::Ui, p: &Palette, rect: Rect, place: Option<&Spot>) {
        let lands = match place {
            Some(spot) => self.spot.as_ref() == Some(spot),
            None => self.board,
        };
        if lands {
            paint(ui, p, rect, Strength::Soft, self.ok);
        }
    }
}

fn landing_id() -> egui::Id {
    egui::Id::unique("outfit_studio_landing")
}

fn under_id() -> egui::Id {
    egui::Id::unique("outfit_studio_drop_under")
}

fn said_id() -> egui::Id {
    egui::Id::unique("outfit_studio_drop_said")
}

/// The landing of what is carried: planned by the first place that asks,
/// kept for the next frames of the drag while nothing it reads changes.
pub(super) fn of(ctx: &egui::Context, view: &View, carry: &Carry, add: bool) -> Arc<Landing> {
    let key = Key::new(ctx, view, carry, add);
    if let Some(found) = ctx.data(|d| d.get_temp::<Arc<Landing>>(landing_id())).filter(|l| l.key == key) {
        return found;
    }
    let landing = Arc::new(Landing::new(view, carry, add, key));
    ctx.data_mut(|d| d.insert_temp(landing_id(), landing.clone()));
    landing
}

/// The plan of letting go on the place under the pointer.
pub(super) struct Under {
    key: Key,
    place: Spot,
    pub(super) planned: Result<board::Change, Refusal>,
    /// What letting go there does, for the ghost.
    pub(super) line: Option<Line>,
    /// What letting go there takes off besides (`clash`).
    pub(super) off: clash::Off,
}

impl Under {
    /// Letting go there changes something: the strong mark; else only an
    /// outline (a look whose body pieces are all worn, let go of on the body).
    pub(super) fn changes(&self) -> bool {
        self.planned.as_ref().is_ok_and(changes)
    }
}

/// The plan for `place` under the pointer, kept while the pointer stays on
/// it and nothing the plan reads changes.
pub(super) fn under(ctx: &egui::Context, view: &View, carry: &Carry, add: bool, place: &Spot) -> Arc<Under> {
    let key = Key::new(ctx, view, carry, add);
    if let Some(found) = ctx
        .data(|d| d.get_temp::<Arc<Under>>(under_id()))
        .filter(|u| u.key == key && u.place == *place)
    {
        return found;
    }
    let planned = plan(view, &carry.what, Some(place), add);
    let off = clash::Off::of(view, &carry.what, Some(place), &planned);
    let line = line(view, &carry.what, place, &planned, add, &off);
    let under = Arc::new(Under {
        key,
        place: place.clone(),
        planned,
        line,
        off,
    });
    ctx.data_mut(|d| d.insert_temp(under_id(), under.clone()));
    under
}

/// What letting go right where the pointer is does, said by the place (or
/// the wardrobe) under it this frame, for the ghost.
#[derive(Clone)]
struct Said {
    pass: u64,
    line: Option<Line>,
    /// What letting go there takes off besides, in the warning colour
    /// (`clash`).
    warn: Option<String>,
    /// The alpha and the HUD that go along with what it replaces (`along`).
    along: Option<String>,
}

/// Tells the ghost what letting go under the pointer does this frame; none
/// when nothing happens there.
pub(super) fn say(ctx: &egui::Context, line: Option<Line>) {
    say_warned(ctx, line, &clash::Off::default());
}

/// `say`, with what letting go there takes off besides the swap of the
/// place (`clash::Off::text`) and along with it (`clash::Off::along`).
pub(super) fn say_warned(ctx: &egui::Context, line: Option<Line>, off: &clash::Off) {
    let said = Said {
        pass: ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT),
        line,
        warn: off.text.clone(),
        along: off.along.clone(),
    };
    ctx.data_mut(|d| d.insert_temp(said_id(), said));
}

/// The carried thing's name, and what letting go does: at the place under
/// the pointer when one said it this frame, else where it lands by itself.
/// Read after the window's places are drawn (`carried_ghost`).
pub(super) fn ghost_text(ctx: &egui::Context, carry: &Carry) -> (Option<String>, Option<Line>) {
    let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
    let landing = ctx
        .data(|d| d.get_temp::<Arc<Landing>>(landing_id()))
        .filter(|l| l.key.what == carry.what && l.key.from_board == carry.from_board);
    let line = match ctx.data(|d| d.get_temp::<Said>(said_id())).filter(|s| s.pass == pass) {
        Some(said) => said.line,
        None => landing.as_ref().and_then(|l| l.line.clone()),
    };
    (landing.map(|l| l.label.clone()), line)
}

/// What letting go takes off besides the swap of the place, for the
/// ghost's warning line, and the alpha and the HUD that go along with what
/// it replaces, for its last one: at the place under the pointer when one
/// said it this frame, else where it lands by itself (`clash`).
pub(super) fn ghost_warn(ctx: &egui::Context, carry: &Carry) -> (Option<String>, Option<String>) {
    let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
    match ctx.data(|d| d.get_temp::<Said>(said_id())).filter(|s| s.pass == pass) {
        Some(said) => (said.warn, said.along),
        None => ctx
            .data(|d| d.get_temp::<Arc<Landing>>(landing_id()))
            .filter(|l| l.key.what == carry.what && l.key.from_board == carry.from_board)
            .map(|l| (l.off.text.clone(), l.off.along.clone()))
            .unwrap_or_default(),
    }
}

/// How strongly a place shows the carried thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strength {
    /// Where it lands by itself, out of the pointer's way.
    Soft,
    /// Under the pointer.
    Strong,
    /// Under the pointer, an outline only: the board around the places (the
    /// places inside keep their own marks), or a place where nothing changes.
    Outline,
}

/// The mark of a place over `rect`, painted over what the place shows: the
/// accent when the drop works, red when it is refused.
pub(super) fn paint(ui: &egui::Ui, p: &Palette, rect: Rect, strength: Strength, ok: bool) {
    let painter = ui.painter_at(rect.expand(1.0));
    mark(&painter, p, rect, ui.visuals().window_corner_radius, strength, ok);
}

fn mark(painter: &egui::Painter, p: &Palette, rect: Rect, radius: egui::CornerRadius, strength: Strength, ok: bool) {
    let (wash, line) = if ok { (p.violet, p.violet_light) } else { (p.danger, p.danger) };
    let (fill, stroke) = match strength {
        Strength::Soft => (0.08, egui::Stroke::new(1.5, line.gamma_multiply(0.7))),
        Strength::Strong => (if ok { 0.22 } else { 0.12 }, egui::Stroke::new(2.5, line)),
        Strength::Outline => (0.0, egui::Stroke::new(1.5, line)),
    };
    if fill > 0.0 {
        painter.rect_filled(rect, radius, wash.gamma_multiply(fill));
    }
    painter.rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
}

/// An icon of the theme's set, centred on `center`, through `painter` (so
/// it keeps to the painter's clip).
fn glyph(painter: &egui::Painter, name: &str, center: egui::Pos2, side: f32, color: egui::Color32) {
    if let Some(t) = icons::global(name) {
        painter.image(
            t.id(),
            Rect::from_center_size(center, Vec2::splat(side)),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            color,
        );
    }
}

/// Why a place refuses, in a compact red pill under its header, inside the
/// part of the place in sight (a place half scrolled away keeps its pill).
/// Only for what the inventory window carries: a card of the Studio says it
/// itself beside the pointer (`ghost`), and twice would hide what the place
/// holds.
pub(super) fn refusal_pill(ui: &egui::Ui, p: &Palette, rect: Rect, text: &str) {
    if !ghost_says(ui.ctx()) {
        header_pill(ui, p, rect, text, "ban", p.danger);
    }
}

/// Whether the carried thing says beside the pointer what letting go does.
pub(super) fn ghost_says(ctx: &egui::Context) -> bool {
    egui::DragAndDrop::has_payload_of_type::<Carry>(ctx)
}

/// What a drop takes off besides the swap of its place, in the refusal
/// pill's shape and spot, in the warning colour (`clash`).
pub(super) fn warning_pill(ui: &egui::Ui, p: &Palette, rect: Rect, text: &str) {
    header_pill(ui, p, rect, text, "alert-triangle-filled", p.warn);
}

/// A compact pill under a place's header, its icon and words in the navy
/// on `fill`.
fn header_pill(ui: &egui::Ui, p: &Palette, rect: Rect, text: &str, icon: &str, fill: egui::Color32) {
    let shown = rect.intersect(ui.clip_rect());
    let room = shown.width() - 16.0;
    if room < 60.0 || shown.height() < HEADER + PILL + 4.0 {
        return;
    }
    let galley = widgets::elided_galley(ui, RichText::new(text).size(11.5).color(p.navy), room - 30.0);
    let size = Vec2::new(galley.size().x + 30.0, PILL);
    let top = (rect.top() + HEADER).max(shown.top() + 4.0);
    let pill = Rect::from_center_size(pos2(shown.center().x, top + size.y / 2.0), size);
    let painter = ui.painter_at(shown);
    painter.rect_filled(pill, ui.visuals().window_corner_radius, fill);
    glyph(&painter, icon, pos2(pill.left() + 13.0, pill.center().y), 13.0, p.navy);
    widgets::paint_row_text(&painter, galley, pill.left() + 24.0, pill.center().y, p.navy);
}

/// The wardrobe while a worn piece is carried from the board: a Take off
/// zone over its cards, soft from the start of the drag and strong under the
/// pointer, red for what never comes off (a body part, which only another
/// one replaces); taken off on release. `rect`: the wardrobe under its tabs.
pub(super) fn take_off_zone(ui: &egui::Ui, p: &Palette, view: &View, out: &mut Out, rect: Rect) {
    let Some(carry) = egui::DragAndDrop::payload::<Carry>(ui.ctx()) else {
        return;
    };
    let id = match &carry.what {
        Carried::Item(id) if carry.from_board => *id,
        _ => return,
    };
    let comes_off = !view.worn_board().take_off(&[id]).remove.is_empty();
    let over = ui.rect_contains_pointer(rect);
    let zone = rect.shrink(2.0);
    let radius = ui.visuals().window_corner_radius;
    let painter = ui.painter_at(rect);
    // the cards fade behind the zone: nothing else of the wardrobe counts
    // while the piece is carried
    painter.rect_filled(zone, radius, p.panel.gamma_multiply(if over { 0.88 } else { 0.72 }));
    mark(
        &painter,
        p,
        zone,
        radius,
        if over { Strength::Strong } else { Strength::Soft },
        comes_off,
    );
    let (icon, title, under) = if comes_off {
        (
            "circle-x-filled",
            aurora_i18n::tr!("outfit-studio-take-off").to_string(),
            view.name(id),
        )
    } else {
        (
            "lock-filled",
            aurora_i18n::tr!("outfit-studio-drop-stays").to_string(),
            aurora_i18n::tr!("outfit-studio-drop-stays-tip").to_string(),
        )
    };
    let accent = if comes_off { p.violet_light } else { p.danger };
    let width = (zone.width() - 32.0).max(40.0);
    let title_galley = widgets::elided_galley(ui, RichText::new(title.as_str()).size(18.0).strong().color(p.ink), width);
    let under_galley = widgets::elided_galley(ui, RichText::new(under).size(12.0).color(p.muted), width);
    let (title_size, under_size) = (title_galley.size(), under_galley.size());
    let middle = zone.center().x;
    let mut y = zone.center().y - (ZONE_ICON + 10.0 + title_size.y + 4.0 + under_size.y) / 2.0;
    glyph(&painter, icon, pos2(middle, y + ZONE_ICON / 2.0), ZONE_ICON, accent);
    y += ZONE_ICON + 10.0;
    painter.galley(pos2(middle - title_size.x / 2.0, y), title_galley, p.ink);
    y += title_size.y + 4.0;
    painter.galley(pos2(middle - under_size.x / 2.0, y), under_galley, p.muted);
    if !over {
        return;
    }
    say(
        ui.ctx(),
        Some(Line {
            text: title,
            icon,
            refused: !comes_off,
        }),
    );
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        if comes_off {
            act(view, out, Carried::Item(id), None, false);
        } else {
            out.message = Some((aurora_i18n::tr!("outfit-studio-drop-stays-tip").to_string(), true));
        }
    }
}

/// What the ghost shows of the carried thing.
pub(super) struct Ghost<'a> {
    pub(super) picture: Option<&'a egui::TextureHandle>,
    /// The icon in the picture's corner (`extra_icons::corner_icon`).
    pub(super) corner: Option<&'static str>,
    /// The icon a picture-less item shows (`placeholder`).
    pub(super) glyph: (&'a str, egui::Color32),
    pub(super) name: String,
    /// How many items come along: a badge on the picture past one.
    pub(super) count: usize,
    /// What letting go takes off besides the swap of the place, in the
    /// warning colour under the line (`ghost_warn`).
    pub(super) warn: Option<String>,
    /// The alpha and the HUD that come off along with what it replaces, in
    /// the quiet colour under the others (`ghost_warn`).
    pub(super) along: Option<String>,
}

/// The carried thing under the pointer, at `at`, above every window: its
/// picture, its name, what letting go does in one line, what it takes off
/// besides in a warning line, and what goes along with it in a last one.
pub(super) fn ghost(ctx: &egui::Context, p: &Palette, at: egui::Pos2, card: &Ghost, line: Option<&Line>) {
    widgets::drag_ghost(ctx, p, "outfit_studio_ghost", at, |ui| {
        widgets::overlay(ui, p, egui::Margin::same(6), |ui| {
            let name = widgets::elided_galley(ui, RichText::new(card.name.as_str()).size(12.5).strong().color(p.ink), GHOST_TEXT);
            let said = line.map(|line| {
                let color = if line.refused { p.danger } else { p.violet_light };
                let text = RichText::new(line.text.as_str()).size(11.5).color(color);
                (line.icon, color, widgets::elided_galley(ui, text, GHOST_TEXT - 18.0))
            });
            let warned = card.warn.as_deref().map(|text| {
                let text = RichText::new(text).size(11.5).color(p.warn);
                widgets::elided_galley(ui, text, WARN_TEXT - 18.0)
            });
            let along = card.along.as_deref().map(|text| {
                let text = RichText::new(text).size(11.5).color(p.muted);
                widgets::elided_galley(ui, text, WARN_TEXT - 18.0)
            });
            let text_width = said
                .as_ref()
                .map_or(0.0, |(_, _, g)| g.size().x + 18.0)
                .max(warned.as_ref().map_or(0.0, |g| g.size().x + 18.0))
                .max(along.as_ref().map_or(0.0, |g| g.size().x + 18.0))
                .max(name.size().x);
            let name_height = name.size().y;
            let height = name_height
                + said.as_ref().map_or(0.0, |(_, _, g)| 3.0 + g.size().y)
                + warned.as_ref().map_or(0.0, |g| 3.0 + g.size().y)
                + along.as_ref().map_or(0.0, |g| 3.0 + g.size().y);
            // four lines stand a little taller than the picture
            let (rect, _) = ui.allocate_exact_size(Vec2::new(GHOST + 10.0 + text_width, GHOST.max(height)), Sense::hover());
            let pic = Rect::from_min_size(rect.min, Vec2::splat(GHOST));
            ui.painter().rect_filled(pic, ui.visuals().widgets.inactive.corner_radius, p.field);
            match card.picture {
                Some(t) => {
                    paint_cover(ui, pic, t);
                    if let Some(icon) = card.corner {
                        extra_icons::paint_corner(ui, p, icon, pic, false);
                    }
                }
                None => placeholder::paint(ui, p, pic, &card.name, card.glyph),
            }
            if card.count > 1 {
                badge(ui, p, pic, card.count);
            }
            let left = pic.right() + 10.0;
            let top = rect.center().y - height / 2.0;
            ui.painter().galley(pos2(left, top), name, p.ink);
            let mut y = top + name_height;
            if let Some((icon, color, galley)) = said {
                y += 3.0;
                let h = galley.size().y;
                glyph(ui.painter(), icon, pos2(left + 7.0, y + h / 2.0), 13.0, color);
                ui.painter().galley(pos2(left + 18.0, y), galley, color);
                y += h;
            }
            if let Some(galley) = warned {
                y += 3.0;
                let h = galley.size().y;
                glyph(ui.painter(), "alert-triangle-filled", pos2(left + 7.0, y + h / 2.0), 13.0, p.warn);
                ui.painter().galley(pos2(left + 18.0, y), galley, p.warn);
                y += h;
            }
            if let Some(galley) = along {
                y += 3.0;
                let h = galley.size().y;
                glyph(ui.painter(), "circle-minus", pos2(left + 7.0, y + h / 2.0), 13.0, p.muted);
                ui.painter().galley(pos2(left + 18.0, y), galley, p.muted);
            }
        });
    });
}

/// How many items the ghost carries, on the accent at the picture's corner.
fn badge(ui: &egui::Ui, p: &Palette, pic: Rect, count: usize) {
    let galley = ui
        .painter()
        .layout_no_wrap(count.to_string(), egui::FontId::proportional(11.5), p.on_accent);
    let size = Vec2::new((galley.size().x + 10.0).max(20.0), 20.0);
    let rect = Rect::from_min_size(pos2(pic.right() - size.x - 3.0, pic.top() + 3.0), size);
    ui.painter().rect_filled(rect, ui.visuals().window_corner_radius, p.violet);
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, p.on_accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn change(remove: &[u128], wear: &[u128]) -> board::Change {
        board::Change {
            remove: remove.iter().map(|n| id(*n)).collect(),
            wear: wear.iter().map(|n| id(*n)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_piece_says_what_it_replaces_else_where_it_goes() {
        let top = Spot::Place(Place::Top);
        assert_eq!(says(true, &top, &Ok(change(&[2], &[1]))), Some(Says::Replaces(vec![id(2)])));
        assert_eq!(says(true, &top, &Ok(change(&[], &[1]))), Some(Says::PutOn(top.clone())));
        let makeup = Spot::Own("makeup".to_string());
        assert_eq!(says(true, &makeup, &Ok(change(&[], &[1]))), Some(Says::PutOn(makeup.clone())));
    }

    #[test]
    fn a_worn_piece_moved_says_where_it_now_belongs() {
        let moved = Ok(board::Change {
            learn: Some((id(1), Place::Jewelry)),
            ..Default::default()
        });
        let jewelry = Spot::Place(Place::Jewelry);
        assert_eq!(says(true, &jewelry, &moved), Some(Says::MovesTo(jewelry.clone())));
        let tagged = Ok(board::Change {
            tag: Some((id(1), "makeup".to_string())),
            ..Default::default()
        });
        let own = Spot::Own("makeup".to_string());
        assert_eq!(says(true, &own, &tagged), Some(Says::MovesTo(own.clone())));
        assert_eq!(says(true, &own, &Ok(board::Change::default())), None, "nothing changes");
    }

    #[test]
    fn a_look_or_a_selection_says_what_it_swaps_else_how_many_go_on() {
        let top = Spot::Place(Place::Top);
        assert_eq!(
            says(false, &top, &Ok(change(&[5, 6], &[1, 2, 3]))),
            Some(Says::Replaces(vec![id(5), id(6)]))
        );
        assert_eq!(says(false, &top, &Ok(change(&[], &[1, 2, 3]))), Some(Says::Pieces(3)));
        // a look let go of on the body is still a look: the place is not where it goes
        let body = Spot::Place(Place::Body);
        assert_eq!(says(false, &body, &Ok(change(&[], &[1]))), Some(Says::Pieces(1)));
        assert_eq!(says(false, &top, &Ok(change(&[], &[]))), None);
    }

    #[test]
    fn a_refused_drop_says_why() {
        let refused = Err(Refusal::WrongPlace { belongs: Place::Shoes });
        assert_eq!(
            says(true, &Spot::Place(Place::Top), &refused),
            Some(Says::Refused(Refusal::WrongPlace { belongs: Place::Shoes }))
        );
        assert_eq!(
            says(false, &Spot::Place(Place::Top), &Err(Refusal::AlreadyOn)),
            Some(Says::Refused(Refusal::AlreadyOn))
        );
    }

    #[test]
    fn the_line_leaves_the_clashing_pieces_to_the_warning() {
        let spot = Spot::Place(Place::Dress);
        // a dress over a top and a bottom: both come off as a clash, so the
        // line says where the dress goes, and the warning what comes off
        let dress = Ok(change(&[5, 6], &[1]));
        assert_eq!(
            says(true, &spot, &swapped(&dress, &[id(5), id(6)])),
            Some(Says::PutOn(spot.clone()))
        );
        // an old dress swapped, the top as a clash: the swap stays in the line
        let both = Ok(change(&[4, 5], &[1]));
        assert_eq!(says(true, &spot, &swapped(&both, &[id(5)])), Some(Says::Replaces(vec![id(4)])));
        let refused: Result<board::Change, Refusal> = Err(Refusal::AlreadyOn);
        assert_eq!(swapped(&refused, &[id(5)]), refused);
        // the old dress's alpha and HUD have a line of their own
        let whole = Ok(board::Change {
            along: vec![id(8), id(9)],
            ..change(&[4, 8, 9], &[1])
        });
        assert_eq!(says(true, &spot, &swapped(&whole, &[])), Some(Says::Replaces(vec![id(4)])));
    }

    #[test]
    fn only_a_change_that_does_something_counts() {
        assert!(!changes(&board::Change::default()));
        assert!(changes(&change(&[1], &[])));
        assert!(changes(&change(&[], &[1])));
        assert!(changes(&board::Change {
            learn: Some((id(1), Place::Accessories)),
            ..Default::default()
        }));
        assert!(changes(&board::Change {
            tag: Some((id(1), "makeup".to_string())),
            ..Default::default()
        }));
    }
}
