//! The clash warning and the Always add mode of the Outfit Studio (Aurora's
//! own). While a card is carried, what letting it go would take off besides
//! the swap of the place it lands on (`model::clash`: the piece on the point
//! a body piece or a HUD goes to, the top and the bottom a dress takes off,
//! the shape another shape replaces) shows before it happens: the ghost
//! says it in the warning colour, the place under the pointer in a pill
//! under its header, and every other place that would lose a piece is
//! outlined with the piece's name. Always add (the top bar's switch, and a
//! row of the Studio's settings) makes every drop and click add the piece
//! beside what its place holds, as Shift does without it; Shift then swaps
//! once. A place locked to add (`place_lock`) does the same for itself
//! alone. Only a body part or the physics layer still replaces its type,
//! and the ghost says so.

use super::*;
use crate::world::outfit_studio::clash::{Clash, Why};

/// The icon of Always add, here and on the top bar's switch.
pub(super) const ADD_ICON: &str = "layers-intersect";

/// Whether a drop or a click adds rather than swaps: Shift held (or a menu
/// row asking for the other way than a click), turned around by Always add.
pub(super) fn adds(view: &View, shift: bool) -> bool {
    shift != view.data.view.always_add
}

/// The Always add row of the Studio's settings menu (`settings::menu`): it
/// stays on until turned off, kept with the Studio's data.
pub(super) fn settings(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let _ = st;
    let mut on = view.data.view.always_add;
    if menu::toggle_tip(
        ui,
        p,
        ADD_ICON,
        aurora_i18n::tr!("outfit-studio-always-add"),
        &mut on,
        aurora_i18n::tr!("outfit-studio-always-add-tip"),
    ) {
        out.edits.push(Edit::AlwaysAdd(on));
    }
}

/// The tooltip of a wardrobe card that is not worn: what a click does, and
/// what Shift does then.
pub(super) fn card_tip(view: &View) -> &'static str {
    if view.data.view.always_add {
        aurora_i18n::tr!("outfit-studio-card-tip-adding")
    } else {
        aurora_i18n::tr!("outfit-studio-card-tip")
    }
}

/// The icon and words of the item menu's row that wears the other way than
/// a click (`menus::wear_rows`): keep what the place holds, or, under
/// Always add or on `place` locked to add (`board::adds_on`), swap it.
pub(super) fn other_way(view: &View, place: Place) -> (&'static str, &'static str) {
    // what a click does there
    if board::adds_on(view.data, adds(view, false), place) {
        ("replace-filled", aurora_i18n::tr!("outfit-studio-wear-replace"))
    } else {
        ("plus", aurora_i18n::tr!("outfit-studio-wear-add"))
    }
}

/// What a planned drop takes off that the user may not see coming, ready to
/// show (`model::clash::clashes`); empty for a refused drop.
#[derive(Clone, Debug, Default)]
pub(super) struct Off {
    /// The words of the ghost's warning line and of the place's pill:
    /// "Takes Lelutka Head off the Skull".
    pub(super) text: Option<String>,
    /// The pieces that come off, by the place of the look that shows them.
    pub(super) by_spot: Vec<(Spot, Vec<Uuid>)>,
    /// Every piece that comes off this way: the line that says what the
    /// place swaps ("Replaces …") leaves them to the warning.
    pub(super) items: Vec<Uuid>,
    /// The words of the ghost's last line: the alpha and the HUD that come
    /// off along with the pieces replaced (`along::hint`). No warning: they
    /// are of no use without them.
    pub(super) along: Option<String>,
}

impl Off {
    /// What letting `what` go on `target` takes off besides the swap of its
    /// place, from the plan `drag::plan` made of it.
    pub(super) fn of(view: &View, what: &Carried, target: Option<&Spot>, planned: &Result<board::Change, Refusal>) -> Off {
        let Ok(change) = planned else {
            return Off::default();
        };
        let along = along::hint(view, change);
        let found = model::clash::clashes(view.data, view.worn, |id| view.info(id), change, landing(what, target));
        if found.is_empty() {
            return Off { along, ..Off::default() };
        }
        let mut by_spot: Vec<(Spot, Vec<Uuid>)> = Vec::new();
        for clash in &found {
            // where the look shows the piece, else the place it is taken from
            let from = match clash.why {
                Why::Place(place) => Some(Spot::Place(place)),
                Why::Point(_) | Why::Kind => None,
            };
            let Some(spot) = view.spot(clash.item).or(from) else {
                continue;
            };
            match by_spot.iter_mut().find(|(s, _)| *s == spot) {
                Some((_, items)) => items.push(clash.item),
                None => by_spot.push((spot, vec![clash.item])),
            }
        }
        Off {
            text: Some(words(view, &found)),
            by_spot,
            items: found.iter().map(|c| c.item).collect(),
            along,
        }
    }
}

/// The place a single dropped piece lands on: the fixed place it was let go
/// of. None for a look or a selection, whose pieces go on their own places,
/// and for a category's own place, which never swaps.
fn landing(what: &Carried, target: Option<&Spot>) -> Option<Place> {
    match (what, target) {
        (Carried::Item(_), Some(Spot::Place(place))) => Some(*place),
        _ => None,
    }
}

/// The pieces of `found` taken off for `why`.
fn taken(found: &[Clash], why: impl Fn(Why) -> bool) -> Vec<Uuid> {
    found.iter().filter(|c| why(c.why)).map(|c| c.item).collect()
}

/// The clashes in words, one sentence per reason: the pieces on each point
/// a new piece goes to, those of the places it empties, the body parts it
/// replaces.
fn words(view: &View, found: &[Clash]) -> String {
    let mut points: Vec<u8> = Vec::new();
    for clash in found {
        if let Why::Point(point) = clash.why
            && !points.contains(&point)
        {
            points.push(point);
        }
    }
    let mut parts: Vec<String> = Vec::new();
    for point in points {
        let items = taken(found, |why| why == Why::Point(point));
        parts.push(aurora_i18n::tr!(
            "outfit-studio-clash-point",
            names = view.names(&items),
            point = point_label(view.world, point)
        ));
    }
    let placed = taken(found, |why| matches!(why, Why::Place(_)));
    if !placed.is_empty() {
        parts.push(aurora_i18n::tr!("outfit-studio-clash-place", names = view.names(&placed)));
    }
    let kinds = taken(found, |why| why == Why::Kind);
    if !kinds.is_empty() {
        parts.push(aurora_i18n::tr!("outfit-studio-clash-kind", names = view.names(&kinds)));
    }
    parts.join(" · ")
}

/// What the line under the board adds after a change (`act`): under an add,
/// the pieces a swap would have taken off and that stay beside the new one
/// (the mode shows in what it did); the body part or physics layer the
/// outfit swapped by itself, which the change's own list of what came off
/// does not hold. `add`: Shift, turned around by Always add (`adds`); a
/// place locked to add turns it around again (`board::adds_on`).
pub(super) fn after(view: &View, what: &Carried, target: Option<&Spot>, add: bool, change: &board::Change) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let (Carried::Item(id), Some(Spot::Place(place))) = (what, target)
        && board::adds_on(view.data, add, *place)
        && change.wear.contains(id)
        && let Ok(swap) = view.worn_board().swap_item(*id, *place)
        && !swap.remove.is_empty()
    {
        parts.push(aurora_i18n::tr!("outfit-studio-msg-added", names = view.names(&swap.remove)));
    }
    let found = model::clash::clashes(view.data, view.worn, |id| view.info(id), change, landing(what, target));
    let swapped = taken(&found, |why| why == Why::Kind);
    if !swapped.is_empty() {
        parts.push(aurora_i18n::tr!("outfit-studio-msg-replaced", names = view.names(&swapped)));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// What comes off where, told by the place under the pointer (or the board
/// around the places) to the places drawn after it in this pass and before
/// it in the next one.
#[derive(Clone)]
struct Told {
    pass: u64,
    by_spot: Vec<(Spot, Vec<Uuid>)>,
}

fn told_id() -> egui::Id {
    egui::Id::unique("outfit_studio_clash_told")
}

/// Tells the other places what letting go under the pointer takes off from
/// them; an empty `off` clears what the last place told.
pub(super) fn tell(ctx: &egui::Context, off: &Off) {
    let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
    ctx.data_mut(|d| {
        d.insert_temp(
            told_id(),
            Told {
                pass,
                by_spot: off.by_spot.clone(),
            },
        )
    });
}

/// The place under the pointer (`drop_target`): tells the other places what
/// letting go takes off (`tell`), and with `pill` says it under its header
/// in the warning colour, unless the ghost says it (`drag::ghost_says`), as
/// it does for the board around the places.
pub(super) fn hovered(ui: &egui::Ui, p: &Palette, rect: Rect, off: &Off, pill: bool) {
    tell(ui.ctx(), off);
    if pill
        && !drag::ghost_says(ui.ctx())
        && let Some(text) = &off.text
    {
        drag::warning_pill(ui, p, rect, text);
    }
}

/// A place out of the pointer's way that letting go would take a piece off:
/// outlined in the warning colour, the piece's name in a pill. What the
/// place under the pointer told this pass or the last one, else what the
/// carried thing takes off where it lands by itself (`by_itself`, the
/// landing's, from the first moment of the drag).
pub(super) fn mark(ui: &egui::Ui, p: &Palette, view: &View, rect: Rect, place: Option<&Spot>, by_itself: &Off) {
    let Some(spot) = place else {
        return;
    };
    let pass = ui.ctx().cumulative_pass_nr_for(egui::ViewportId::ROOT);
    let told = ui.ctx().data(|d| d.get_temp::<Told>(told_id())).filter(|t| t.pass + 1 >= pass);
    let list = match &told {
        Some(told) => &told.by_spot,
        None => &by_itself.by_spot,
    };
    let Some((_, items)) = list.iter().find(|(s, _)| s == spot) else {
        return;
    };
    let painter = ui.painter_at(rect.expand(1.0));
    let radius = ui.visuals().window_corner_radius;
    painter.rect_filled(rect, radius, p.warn.gamma_multiply(0.08));
    painter.rect_stroke(
        rect,
        radius,
        egui::Stroke::new(1.5, p.warn.gamma_multiply(0.8)),
        egui::StrokeKind::Inside,
    );
    drag::warning_pill(
        ui,
        p,
        rect,
        &aurora_i18n::tr!("outfit-studio-clash-comes-off", names = view.names(items)),
    );
}
