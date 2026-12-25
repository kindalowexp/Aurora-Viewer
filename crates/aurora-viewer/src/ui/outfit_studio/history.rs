//! The history of the Studio (`model::history`): a row for each moment, the
//! newest first, in the side panel (`side`) or opened large over the look.
//! A row is an outfit the user wore, named after the change that led to it,
//! with the pictures of what that change put on (dimmed: what it took off,
//! when it only took off) and how long ago it was; the row of what is worn
//! now says "Now". A click wears a moment again and loses none of the
//! others. The right button adds a row's pieces, or one of them, beside
//! what is worn, as does a picture dragged onto the look: nothing comes off
//! for them. It also removes a row, or empties the list, which asks first
//! (`dialog`). Undo and Redo (`top_bar`, `keys`) are steps in the same list
//! (`here`). Aurora's own.

use super::*;
use crate::world::outfit_studio::history::{self as moments, Step};
use crate::world::outfit_studio::recall::{self, Recall};
use std::borrow::Cow;

/// A moment of the history, and the pictures of its strip.
const MOMENT: f32 = 30.0;
const MOMENT_PIC: f32 = 24.0;
const MOMENT_GAP: f32 = 3.0;
/// The margins of a moment's row: before the strip, after it, before the
/// age, after it.
const MOMENT_MARGINS: f32 = 4.0 + 8.0 + 8.0 + 4.0;
/// The least room left to a moment's label: the strip drops pictures
/// before the label gets narrower.
const LABEL_MIN: f32 = 84.0;
/// The room of a moment's age ("59 min") when counting the strip's
/// pictures; the age itself is measured.
const AGE_ROOM: f32 = 40.0;
/// A cut after a word that keeps less of the room than this gives way to a
/// cut at a letter (a long first word).
const KEEP: f32 = 0.6;
/// What a cut after a word leaves hanging, dropped before the "…":
/// "Tangerine - Garden /" reads "Tangerine - Garden…".
const HANGING: &[char] = &['-', '–', '—', '/', '\\', '|', ',', ';', ':', '·', '(', '[', '{', '+', '&'];
/// The bar at the left edge of the row worn now.
const NOW_BAR: f32 = 3.0;
/// The accent's wash over that row.
const NOW_WASH: f32 = 0.18;
/// How much the field's face covers a picture the change took off.
const OFF_VEIL: f32 = 0.6;
/// A large row: the room around its parts, and between two pictures.
const LARGE_PAD: f32 = 14.0;
const LARGE_GAP: f32 = 6.0;
/// Its two buttons, one over the other.
const LARGE_BUTTON: f32 = 28.0;
/// Between two lines of its words.
const LARGE_LINE: f32 = 20.0;
/// The same where there are four: the row is no taller for them.
const LARGE_LINE_OF_FOUR: f32 = 17.0;

/// The history, newest first, in the height left under the other
/// sections: its header, then its rows.
pub(super) fn section(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    ui.add_space(side::APART);
    let section = side::Section::History;
    let count = view.data.history.len();
    let open = side::header(ui, p, st, section, count, &mut |ui, st| clear_button(ui, p, view, st, out));
    if open && !side::is_large(ui, p, st, section) {
        rows(ui, p, view, st, out, false);
    }
}

/// The button that clears the history, for a header's right end: `dialog`
/// asks before anything goes.
pub(super) fn clear_button(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, _out: &mut Out) {
    let tip = aurora_i18n::tr!("outfit-studio-history-clear-tip");
    if widgets::icon_button(ui, p, "trash-filled", tip, !view.data.history.is_empty()) {
        st.history_ask = true;
    }
}

/// Asks once before the history is emptied. What Undo would take back is
/// kept apart (`Data::clear_history`), and the dialog says so.
pub(super) fn dialog(ctx: &egui::Context, p: &Palette, inv: &Inventory, data: Option<&Data>, st: &mut State, out: &mut Out) {
    let Some(data) = data.filter(|_| st.history_ask) else {
        return;
    };
    let size = Vec2::new(0.0, 26.0);
    let mut close = data.history.is_empty();
    let response = widgets::Modal::new(egui::Id::unique("outfit_studio_history_clear")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-history-clear-title"))
                .size(17.0)
                .color(p.ink),
        );
        ui.add_space(4.0);
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-history-clear-body")).color(p.muted));
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let clear = aurora_i18n::tr!("outfit-studio-history-clear-do");
            if widgets::action_button(ui, p, "trash-filled", clear, widgets::ActionKind::Danger, size).clicked() {
                let undo = place(data, inv, &st.outfit.worn, st).undo;
                out.edits.push(Edit::ClearHistory(undo));
                out.message = Some((aurora_i18n::tr!("outfit-studio-history-msg-cleared").to_string(), false));
                close = true;
            }
            let cancel = aurora_i18n::tr!("common-cancel");
            if widgets::action_button(ui, p, "x", cancel, widgets::ActionKind::Flat, size).clicked() {
                close = true;
            }
        });
    });
    if close || response.should_close() {
        st.history_ask = false;
    }
}

/// Where the user is in the history.
#[derive(Clone, Copy, Debug)]
pub(super) struct Here {
    /// The row worn now, or on its way.
    pub(super) now: Option<usize>,
    /// Where Undo and Redo lead; none when there is nothing to undo, or to
    /// do again.
    pub(super) undo: Option<Step>,
    pub(super) redo: Option<Step>,
}

pub(super) fn here(view: &View, st: &State) -> Here {
    place(view.data, view.inv(), view.worn, st)
}

fn place(data: &Data, inv: &Inventory, worn: &[WornItem], st: &State) -> Here {
    let weigh = |w: &WornItem| moments::weigh(inv, &st.missing, w);
    let drifted = !st.history_on_way && data.here().is_some() && !data.wears(worn, &weigh);
    Here {
        now: data.here().filter(|_| !drifted),
        undo: data.undo_step(drifted),
        redo: data.redo_step(drifted),
    }
}

/// What Undo does now, for its tooltip.
pub(super) fn undo_text(view: &View, here: &Here) -> Option<String> {
    let step = here.undo?;
    Some(match here.now.filter(|_| matches!(step, Step::Row(_))) {
        // the change it takes back
        Some(now) => aurora_i18n::tr!("outfit-studio-undo-to", label = name(view, Step::Row(now))),
        None => aurora_i18n::tr!("outfit-studio-history-back-to", name = name(view, step)),
    })
}

/// What Redo does now, for its tooltip.
pub(super) fn redo_text(view: &View, here: &Here) -> Option<String> {
    let step = here.redo?;
    Some(aurora_i18n::tr!("outfit-studio-history-forward-to", name = name(view, step)))
}

/// What the line under the board says once a step is taken.
pub(super) fn step_text(view: &View, to: Step) -> String {
    let name = name(view, to);
    match (to, view.data.here()) {
        (Step::Row(index), Some(at)) if index > at => aurora_i18n::tr!("outfit-studio-history-msg-forward", name = name),
        _ => aurora_i18n::tr!("outfit-studio-history-msg-back", name = name),
    }
}

/// A moment's name, as its row shows it.
fn name(view: &View, step: Step) -> String {
    match step {
        Step::Row(index) => title(view, index, &Told::of(view, index)),
        Step::Kept => {
            let Some(kept) = view.data.moment(step) else {
                return String::new();
            };
            if !kept.label.trim().is_empty() {
                return kept.label.trim().to_owned();
            }
            let items: Vec<Uuid> = kept.items.iter().map(|w| w.item).collect();
            named(view, &telling(view, &items))
        }
    }
}

/// The pieces of `items` a row can show, the most telling first.
fn telling(view: &View, items: &[Uuid]) -> Vec<Uuid> {
    recall::faces(items, |id| piece_rank(view, id), usize::MAX)
}

/// The names of `pieces`; when none is left in the inventory, that.
fn named(view: &View, pieces: &[Uuid]) -> String {
    if pieces.is_empty() {
        aurora_i18n::tr!("outfit-studio-history-gone").to_string()
    } else {
        view.names(pieces)
    }
}

/// What the change that led to a moment did, in the pieces its row shows,
/// the most telling first.
struct Told {
    /// What it put on; for the oldest moment, the whole outfit.
    on: Vec<Uuid>,
    /// What it took off.
    off: Vec<Uuid>,
}

impl Told {
    fn of(view: &View, index: usize) -> Self {
        let recall = match view.recall(index) {
            Some(recall) => Cow::Borrowed(recall),
            // a moment newer than the outfit as last read
            None => Cow::Owned(recalled(view.data, index)),
        };
        Self {
            on: telling(view, &recall.on),
            off: telling(view, &recall.off),
        }
    }

    /// The change only took pieces off: its row shows those.
    fn only_off(&self) -> bool {
        self.on.is_empty() && !self.off.is_empty()
    }

    /// What the row stands for.
    fn pieces(&self) -> &[Uuid] {
        if self.only_off() { &self.off } else { &self.on }
    }
}

fn recalled(data: &Data, index: usize) -> Recall {
    let before = index.checked_sub(1).and_then(|before| data.history.get(before));
    data.history
        .get(index)
        .map(|moment| recall::recall(&moment.items, before.map(|h| h.items.as_slice())))
        .unwrap_or_default()
}

/// A row's name: the change that led to its moment ("Corset", "Took off
/// Corset"), or its pieces when nothing named it.
fn title(view: &View, index: usize, told: &Told) -> String {
    let label = view.data.history.get(index).map_or("", |h| h.label.trim());
    let names = if label.is_empty() {
        named(view, told.pieces())
    } else {
        label.to_owned()
    };
    if told.only_off() {
        aurora_i18n::tr!("outfit-studio-history-took-off", names = names)
    } else {
        names
    }
}

/// What the change did, in lines: what it put on, then what it took off.
fn lines(view: &View, index: usize, told: &Told) -> Vec<String> {
    let mut lines = Vec::new();
    if !told.on.is_empty() {
        let names = view.names(&told.on);
        lines.push(if index == 0 {
            aurora_i18n::tr!("outfit-studio-history-wore", names = names)
        } else {
            aurora_i18n::tr!("outfit-studio-history-put-on", names = names)
        });
    }
    if !told.off.is_empty() {
        lines.push(aurora_i18n::tr!("outfit-studio-history-took-off", names = view.names(&told.off)));
    }
    lines
}

/// Whether what a change did says more than its row's name: "Put on Corset"
/// under "Corset" only repeats it.
fn tells_more(title: &str, did: &str) -> bool {
    !did.is_empty() && !did.ends_with(title)
}

/// What the user asks of the history, done once its rows are drawn.
enum Ask {
    Go(usize),
    Add(Vec<Uuid>),
    Forget(usize),
    Clear,
}

/// A row as it is drawn.
struct Line {
    index: usize,
    big: bool,
    told: Told,
    /// It is what is worn now.
    here: bool,
    /// The outfit is on its way to it: it stays in the list.
    on_way: bool,
    /// The time now.
    now: i64,
}

/// The history's rows, newest first, in the rest of `ui`, which scrolls;
/// a click on a moment wears it again (`back_to`). `big`: the section
/// opened large over the look, with room for larger pictures, the whole
/// names, what each change did, its date, and buttons under the pointer.
pub(super) fn rows(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, big: bool) {
    let count = view.data.history.len();
    if count == 0 {
        side::note(ui, p, aurora_i18n::tr!("outfit-studio-no-history"));
        return;
    }
    let here = here(view, st);
    let on_way = view.data.here().filter(|_| st.history_on_way);
    let now = now();
    let height = if big { large_picture(ui.available_width()) + 16.0 } else { MOMENT };
    let mut ask = None;
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt(("outfit_studio_history", big))
        .auto_shrink([false, false])
        .show_rows(ui, height, count, |ui, rows| {
            for row in rows {
                let index = count - 1 - row;
                let line = Line {
                    index,
                    big,
                    told: Told::of(view, index),
                    here: here.now == Some(index),
                    on_way: on_way == Some(index),
                    now,
                };
                let (_, rect) = ui.allocate_space(Vec2::new(ui.available_width(), height));
                let asked = if big {
                    large(ui, p, view, st, rect, &line)
                } else {
                    small(ui, p, view, st, rect, &line)
                };
                ask = asked.or(ask.take());
            }
        });
    match ask {
        Some(Ask::Go(index)) => back_to(view, out, Step::Row(index)),
        Some(Ask::Add(pieces)) => add(view, out, &pieces),
        Some(Ask::Forget(index)) => out.edits.push(Edit::ForgetMoment(index)),
        Some(Ask::Clear) => st.history_ask = true,
        None => {}
    }
}

/// A row's face and its clicks: the accent's wash and a bar for the one worn
/// now, the raised face under the pointer. Its menu is on the right button.
fn row_face(ui: &mut egui::Ui, p: &Palette, view: &View, rect: Rect, line: &Line, ask: &mut Option<Ask>) -> egui::Response {
    let id = egui::Id::unique(("outfit_studio_history_row", line.big, line.index));
    let resp = ui.interact(rect, id, Sense::click());
    let radius = ui.visuals().window_corner_radius;
    if line.here {
        ui.painter().rect_filled(rect, radius, p.violet.gamma_multiply(NOW_WASH));
        let bar = Rect::from_min_size(rect.min, Vec2::new(NOW_BAR, rect.height()));
        ui.painter().rect_filled(bar, 0.0, p.violet);
    } else if resp.contains_pointer() && !view.changing {
        ui.painter().rect_filled(rect, radius, p.raised);
    }
    if resp.clicked() && !line.here && !view.changing {
        *ask = Some(Ask::Go(line.index));
    }
    menu::context_menu(&resp, p, |ui| menu_rows(ui, p, view, line, ask));
    resp
}

/// The rows every menu of the history has: wear the moment, add its pieces,
/// remove it, clear the list.
fn menu_rows(ui: &mut egui::Ui, p: &Palette, view: &View, line: &Line, ask: &mut Option<Ask>) {
    let wear = aurora_i18n::tr!("outfit-studio-history-wear");
    if menu::item_if(ui, p, "shirt-filled", wear, !line.here && !view.changing) {
        *ask = Some(Ask::Go(line.index));
    }
    let pieces = addable(view, line);
    let label = aurora_i18n::tr!("outfit-studio-history-add");
    if menu::item_tip(ui, p, "plus", label, !pieces.is_empty() && !view.changing, add_tip(&pieces)) {
        *ask = Some(Ask::Add(pieces));
    }
    menu::separator(ui, p);
    if menu::item_if(ui, p, "x", aurora_i18n::tr!("outfit-studio-history-remove"), !line.on_way) {
        *ask = Some(Ask::Forget(line.index));
    }
    if menu::item(ui, p, "trash-filled", aurora_i18n::tr!("outfit-studio-history-clear")) {
        *ask = Some(Ask::Clear);
    }
}

fn add_tip(pieces: &[Uuid]) -> &'static str {
    if pieces.is_empty() {
        aurora_i18n::tr!("outfit-studio-history-add-none")
    } else {
        aurora_i18n::tr!("outfit-studio-history-add-tip")
    }
}

/// The pieces of a row that can go on beside what is worn. The oldest row
/// stands for a whole outfit: its clothes, not the body under them.
fn addable(view: &View, line: &Line) -> Vec<Uuid> {
    let mut pieces = line.told.pieces().to_vec();
    if line.index == 0 {
        pieces.retain(|id| piece_rank(view, *id) == Some(0));
    }
    moments::beside(&pieces, view.worn, |id| view.info(id))
}

/// Puts `pieces` on beside what is worn, each on the point it was last worn
/// on; nothing comes off. One change, so one Undo.
pub(super) fn add(view: &View, out: &mut Out, pieces: &[Uuid]) {
    let wear = moments::beside(pieces, view.worn, |id| view.info(id));
    if view.changing || wear.is_empty() {
        return;
    }
    let label = view.names(&wear);
    let change = board::Change {
        wear: wear.clone(),
        ..Default::default()
    };
    if let Err(refusal) = view.worn_board().within_limits(&change) {
        out.message = Some((refusal_text(&label, refusal), true));
        return;
    }
    let point = |id: Uuid| {
        let worn = view.data.history.iter().rev().flat_map(|h| &h.items);
        worn.filter(|w| w.item == id)
            .map(|w| w.point)
            .find(|point| *point != 0)
            .unwrap_or(0)
    };
    let action = Action::Force {
        remove: Vec::new(),
        wear: wear
            .iter()
            .map(|id| appearance::WearRequest {
                item: *id,
                replace: false,
                point: point(*id),
            })
            .collect(),
    };
    out.goes_with = wear.first().copied();
    out.message = Some((aurora_i18n::tr!("outfit-studio-history-msg-added", names = label.clone()), false));
    out.requests.push(Request::Change { action, label });
}

fn carried_id() -> egui::Id {
    egui::Id::unique("outfit_studio_history_carried")
}

/// Whether what is carried is a picture of the history.
pub(super) fn carries(ctx: &egui::Context) -> bool {
    let ours = ctx.data(|d| d.get_temp::<Arc<Carry>>(carried_id()));
    let carried = egui::DragAndDrop::payload::<Carry>(ctx);
    matches!((ours, carried), (Some(ours), Some(carried)) if Arc::ptr_eq(&ours, &carried))
}

/// The place a dragged picture of the history goes to: its own, beside what
/// is worn, wherever on the look it is let go of. None for any other drag,
/// and for a piece that can only replace one (a body part), which is dropped
/// like any card.
pub(super) fn adding(ctx: &egui::Context, view: &View) -> Option<Spot> {
    let carry = egui::DragAndDrop::payload::<Carry>(ctx).filter(|_| carries(ctx))?;
    let Carried::Item(id) = &carry.what else {
        return None;
    };
    if moments::beside(&[*id], view.worn, |id| view.info(id)).is_empty() {
        return None;
    }
    view.spot(*id)
}

/// Whether Shift counts as held for a piece that is added on `spot`,
/// whatever the keyboard says: Always add and a place locked to add each
/// turn it around (`clash::adds`, `board::adds_on`).
pub(super) fn adds_with(view: &View, spot: &Spot) -> bool {
    let locked = matches!(spot, Spot::Place(place) if board::add_locked(view.data, *place));
    !view.data.view.always_add && !locked
}

/// A picture of a row: a click goes to the moment, a drag onto the look adds
/// the piece, its menu does too. `off`: the change took it off, so it is
/// dimmed.
#[allow(clippy::too_many_arguments)]
fn picture(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    rect: Rect,
    line: &Line,
    id: Uuid,
    off: bool,
    ask: &mut Option<Ask>,
) {
    let key = egui::Id::unique(("outfit_studio_history_piece", line.big, line.index, id));
    let resp = ui.interact(rect, key, Sense::click_and_drag());
    let radius = ui.visuals().widgets.inactive.corner_radius;
    match item_picture(st, view, id) {
        Some(t) => {
            paint_cover(ui, rect, t);
            extra_icons::corner(ui, p, view, id, rect, false);
            if off {
                ui.painter().rect_filled(rect, radius, p.field.gamma_multiply(OFF_VEIL));
            }
        }
        None => {
            let icon = extra_icons::piece(view, id);
            place_tile(ui, p, rect, icon, if off { p.muted_dim } else { p.muted });
        }
    }
    if resp.hovered() || resp.dragged() {
        let stroke = egui::Stroke::new(1.0, p.violet_light);
        ui.painter().rect_stroke(rect, radius, stroke, egui::StrokeKind::Inside);
    }
    if resp.drag_started() {
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Item(id),
                from_board: false,
            },
        );
        // the drag is known by its payload (`adding`)
        if let Some(carry) = egui::DragAndDrop::payload::<Carry>(ui.ctx()) {
            ui.ctx().data_mut(|d| d.insert_temp(carried_id(), carry));
        }
    }
    if resp.clicked() && !line.here && !view.changing {
        *ask = Some(Ask::Go(line.index));
    }
    menu::context_menu(&resp, p, |ui| {
        let one = moments::beside(&[id], view.worn, |id| view.info(id));
        let label = aurora_i18n::tr!("outfit-studio-history-add-one", name = view.name(id));
        if menu::item_tip(ui, p, "plus", &label, !one.is_empty() && !view.changing, add_tip(&one)) {
            *ask = Some(Ask::Add(one));
        }
        menu::separator(ui, p);
        menu_rows(ui, p, view, line, ask);
    });
    if resp.hovered() {
        resp.on_hover_text(format!(
            "{}\n{}",
            view.name(id),
            aurora_i18n::tr!("outfit-studio-history-piece-tip")
        ));
    }
}

/// One moment in the side panel: a strip of small pictures, its name cut
/// after a whole word, and its age on the right, or "Now". The tooltip says
/// it all in full.
fn small(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, line: &Line) -> Option<Ask> {
    let mut ask = None;
    let resp = row_face(ui, p, view, rect, line, &mut ask);
    let slots = slots(rect.width());
    let middle = rect.center().y;
    let tile = |i: usize| {
        Rect::from_min_size(
            pos2(rect.left() + 4.0 + i as f32 * (MOMENT_PIC + MOMENT_GAP), middle - MOMENT_PIC / 2.0),
            Vec2::splat(MOMENT_PIC),
        )
    };
    for (i, id) in line.told.pieces().iter().take(slots).enumerate() {
        picture(ui, p, view, st, tile(i), line, *id, line.told.only_off(), &mut ask);
    }
    let at = view.data.history.get(line.index).map_or(0, |h| h.at);
    let (age, color) = if line.here {
        (aurora_i18n::tr!("outfit-studio-history-now").to_string(), p.violet_light)
    } else {
        (age_short(at, line.now), p.muted)
    };
    let age = ui.painter().layout_no_wrap(age, egui::FontId::proportional(10.5), color);
    let age_left = rect.right() - 4.0 - age.size().x;
    widgets::paint_row_text(ui.painter(), age, age_left, middle, color);
    let title = title(view, line.index, &line.told);
    let font = egui::FontId::proportional(12.0);
    let measure = |text: &str| ui.painter().layout_no_wrap(text.to_owned(), font.clone(), p.ink).size().x;
    // the names start in one column; one too long for it starts right after
    // its own pictures when there are fewer
    let after = |pictures: usize| tile(pictures).left() - MOMENT_GAP + 8.0;
    let room = |left: f32| (age_left - 8.0 - left).max(0.0);
    let mut left = after(slots);
    if measure(&title) > room(left) {
        left = after(line.told.pieces().len().min(slots));
    }
    let room = room(left);
    let shown = shorten(&title, room, measure);
    widgets::paint_elided(ui, &shown, pos2(left, middle), room, font, p.ink);
    if resp.hovered() {
        // a name that says it all is not said twice
        let did = lines(view, line.index, &line.told).into_iter().filter(|did| *did != title);
        let mut tip: Vec<String> = std::iter::once(title.clone()).chain(did).collect();
        tip.push(when(at, line.now));
        if !line.here {
            tip.push(aurora_i18n::tr!("outfit-studio-history-row-tip").to_string());
        }
        resp.on_hover_text(tip.join("\n"));
    }
    ask
}

/// One moment in the large list: its name, what the change did and when on
/// the left, its pictures, and under the pointer the two things a row does.
fn large(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, line: &Line) -> Option<Ask> {
    let mut ask = None;
    let resp = row_face(ui, p, view, rect, line, &mut ask);
    let middle = rect.center().y;
    let left = rect.left() + LARGE_PAD;
    let words = large_words(rect.width());
    let at = view.data.history.get(line.index).map_or(0, |h| h.at);
    let title = title(view, line.index, &line.told);
    let when = if line.here {
        (aurora_i18n::tr!("outfit-studio-history-now").to_string(), p.violet_light)
    } else {
        (when(at, line.now), p.muted)
    };
    let mut said = vec![(title.clone(), 14.0, p.ink)];
    // what went on and what came off, a line each: on one, the second was cut
    let did = lines(view, line.index, &line.told).into_iter();
    said.extend(did.filter(|did| tells_more(&title, did)).map(|did| (did, 12.0, p.muted)));
    said.push((when.0, 11.5, when.1));
    let step = if said.len() > 3 { LARGE_LINE_OF_FOUR } else { LARGE_LINE };
    let first = middle - (said.len() - 1) as f32 * step / 2.0;
    let mut cut = false;
    for (i, (text, size, color)) in said.iter().enumerate() {
        let from = pos2(left, first + i as f32 * step);
        cut |= widgets::paint_elided(ui, text, from, words, egui::FontId::proportional(*size), *color);
    }
    // the two buttons keep their room, so that the pictures do not move
    // when they show
    let wear = aurora_i18n::tr!("outfit-studio-history-wear");
    let more = aurora_i18n::tr!("outfit-studio-history-add");
    let width = widgets::action_button_fit(ui, "shirt-filled", wear).max(widgets::action_button_fit(ui, "plus", more));
    let buttons = rect.right() - LARGE_PAD - width;
    let side = large_picture(rect.width());
    let from = left + words + LARGE_PAD;
    let room = large_slots(buttons - LARGE_PAD - from, side);
    let shown: Vec<(Uuid, bool)> = line
        .told
        .on
        .iter()
        .map(|id| (*id, false))
        .chain(line.told.off.iter().map(|id| (*id, true)))
        .collect();
    let fit = if shown.len() > room { room - 1 } else { shown.len() };
    let tile = |i: usize| {
        let x = from + i as f32 * (side + LARGE_GAP);
        Rect::from_min_size(pos2(x, middle - side / 2.0), Vec2::splat(side))
    };
    for (i, (id, off)) in shown.iter().take(fit).enumerate() {
        picture(ui, p, view, st, tile(i), line, *id, *off, &mut ask);
    }
    if shown.len() > fit {
        let rest = tile(fit);
        ui.painter().rect_filled(rest, ui.visuals().widgets.inactive.corner_radius, p.field);
        ui.painter().text(
            rest.center(),
            egui::Align2::CENTER_CENTER,
            format!("+{}", shown.len() - fit),
            egui::FontId::proportional(14.0),
            p.muted,
        );
    }
    if resp.contains_pointer() && !line.here {
        let pieces = addable(view, line);
        let button = |i: f32| {
            let top = middle - LARGE_BUTTON - 2.0 + i * (LARGE_BUTTON + 4.0);
            Rect::from_min_size(pos2(buttons, top), Vec2::new(width, LARGE_BUTTON))
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(button(0.0)).id_salt(("wear", line.index)));
        let kind = widgets::ActionKind::Primary;
        if widgets::action_button_if(&mut child, p, "shirt-filled", wear, kind, button(0.0).size(), !view.changing).clicked()
            && !view.changing
        {
            ask = Some(Ask::Go(line.index));
        }
        let can = !pieces.is_empty() && !view.changing;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(button(1.0)).id_salt(("add", line.index)));
        let kind = widgets::ActionKind::Flat;
        let added = widgets::action_button_if(&mut child, p, "plus", more, kind, button(1.0).size(), can).on_hover_text(add_tip(&pieces));
        if added.clicked() && can {
            ask = Some(Ask::Add(pieces));
        }
    }
    if cut && resp.hovered() {
        let words: Vec<String> = said.into_iter().map(|(text, ..)| text).collect();
        resp.on_hover_text(words.join("\n"));
    }
    ask
}

/// The side of a large row's pictures, in a list `width` wide.
fn large_picture(width: f32) -> f32 {
    if width < 700.0 {
        56.0
    } else if width < 900.0 {
        64.0
    } else {
        72.0
    }
}

/// The room of a large row's words.
fn large_words(width: f32) -> f32 {
    (width * 0.34).clamp(190.0, 340.0)
}

/// How many pictures `side` wide fit in `room`; one at least.
fn large_slots(room: f32, side: f32) -> usize {
    (((room + LARGE_GAP) / (side + LARGE_GAP)).floor() as i32).max(1) as usize
}

/// "12 minutes ago · 23 December, 14:05": a moment's age and its date and
/// time, in the user's own time.
fn when(at: i64, now: i64) -> String {
    use chrono::{Datelike, Local, Timelike};
    let local = |secs: i64| chrono::DateTime::from_timestamp(secs, 0).map(|t| t.with_timezone(&Local));
    let Some(then) = local(at) else {
        return age_label(at, now);
    };
    let year = (local(now).map(|t| t.year()) != Some(then.year())).then_some(i64::from(then.year()));
    let date = crate::ui::land::day_month(year, then.month() as usize, i64::from(then.day()));
    aurora_i18n::tr!(
        "outfit-studio-history-when",
        age = age_label(at, now),
        date = date,
        time = format!("{:02}:{:02}", then.hour(), then.minute())
    )
}

/// A small tile with a place's icon on a sunken face.
fn place_tile(ui: &egui::Ui, p: &Palette, rect: Rect, icon: &str, color: egui::Color32) {
    ui.painter().rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, p.field);
    paint_glyph(ui, icon, rect.shrink(rect.width() * 0.22), color);
}

/// How telling a piece is among a moment's pictures (`recall::rank`, a
/// category with its own place as telling as the clothes); none for one
/// the viewer keeps on, or one no longer in the inventory.
fn piece_rank(view: &View, id: Uuid) -> Option<u8> {
    if view.pinned.contains(&id) {
        return None;
    }
    Some(match view.spot(id)? {
        Spot::Own(_) => 0,
        Spot::Place(place) => recall::rank(place),
    })
}

/// How many pictures a moment's strip has room for in a row `width` wide:
/// three, fewer before the label gets narrower than `LABEL_MIN`, one at
/// least. The same for every row, so that the labels start in one column.
fn slots(width: f32) -> usize {
    let room = width - MOMENT_MARGINS - LABEL_MIN - AGE_ROOM + MOMENT_GAP;
    ((room / (MOMENT_PIC + MOMENT_GAP)).floor() as i32).clamp(1, 3) as usize
}

/// "< 1 min", "5 min", "3 h", "2 d": a moment's age in the room of its row;
/// the tooltip says it in full (`when`).
fn age_short(at: i64, now: i64) -> String {
    let secs = now.saturating_sub(at).max(0);
    if secs < 60 {
        aurora_i18n::tr!("outfit-studio-age-short-moment").to_string()
    } else if secs < 3600 {
        aurora_i18n::tr!("outfit-studio-age-short-minutes", count = secs / 60)
    } else if secs < 86_400 {
        aurora_i18n::tr!("outfit-studio-age-short-hours", count = secs / 3600)
    } else {
        aurora_i18n::tr!("outfit-studio-age-short-days", count = secs / 86_400)
    }
}

/// `text` as a row `room` points wide shows it: whole when it fits, else
/// cut after its last whole word that fits with "…", the separators left
/// hanging at the cut dropped. A cut that would keep less than `KEEP` of
/// the room (a long first word) gives the text back whole instead, for the
/// painter to cut at a letter. `width` measures a text.
fn shorten(text: &str, room: f32, width: impl Fn(&str) -> f32) -> String {
    let text = text.trim();
    if width(text) <= room {
        return text.to_string();
    }
    let ends: Vec<usize> = text.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i).collect();
    // the longest first: the first that fits keeps the most
    for end in ends.into_iter().rev() {
        let head = text[..end].trim_end_matches(|c: char| c.is_whitespace() || HANGING.contains(&c));
        if head.is_empty() {
            continue;
        }
        let cut = format!("{head}…");
        let cut_width = width(&cut);
        if cut_width <= room {
            return if cut_width >= room * KEEP { cut } else { text.to_string() };
        }
    }
    text.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One point per character, the ellipsis included.
    fn chars(text: &str) -> f32 {
        text.chars().count() as f32
    }

    #[test]
    fn a_label_that_fits_shows_whole() {
        assert_eq!(shorten("Short top", 20.0, chars), "Short top");
        assert_eq!(shorten("  Hat  ", 3.0, chars), "Hat");
    }

    #[test]
    fn a_long_label_ends_after_a_whole_word_without_a_hanging_separator() {
        assert_eq!(
            shorten("#29 Tangerine - Garden / Cropped Top", 25.0, chars),
            "#29 Tangerine - Garden…"
        );
        assert_eq!(shorten("Boots, Ring, Hat +2", 12.0, chars), "Boots, Ring…");
        // a closing quote belongs to its word
        assert_eq!(shorten("ORLENA \"MORNING\" MUTED - Pink", 20.0, chars), "ORLENA \"MORNING\"…");
    }

    #[test]
    fn a_long_first_word_is_left_to_a_cut_at_a_letter() {
        assert_eq!(
            shorten("Supercalifragilistic top", 10.0, chars),
            "Supercalifragilistic top",
            "no word fits: the painter cuts it"
        );
        assert_eq!(
            shorten("A Verylongwordhere", 10.0, chars),
            "A Verylongwordhere",
            "\"A…\" would waste the room"
        );
    }

    #[test]
    fn the_strip_gives_way_to_the_label_one_picture_at_a_time() {
        assert_eq!(slots(0.0), 1);
        assert_eq!(slots(150.0), 1);
        assert_eq!(slots(200.0), 2);
        assert_eq!(slots(230.0), 3);
        assert_eq!(slots(600.0), 3);
        // every width leaves the label its least room once the strip is at one
        for width in [200.0_f32, 230.0, 300.0] {
            let n = slots(width) as f32;
            let label = width - MOMENT_MARGINS - AGE_ROOM - n * (MOMENT_PIC + MOMENT_GAP) + MOMENT_GAP;
            assert!(label >= LABEL_MIN, "{width}: {label}");
        }
    }

    #[test]
    fn a_row_does_not_say_its_name_twice() {
        assert!(!tells_more("Corset", "Put on Corset"));
        assert!(!tells_more("Took off Corset", "Took off Corset"));
        assert!(!tells_more("Corset", ""));
        assert!(tells_more("Corset", "Put on Corset · Took off Shirt"));
        assert!(tells_more("Evening", "Put on Corset"), "a look's own name");
    }

    #[test]
    fn a_large_row_keeps_its_words_its_pictures_and_its_buttons_apart() {
        // the large list from the least window to a maximised one
        for (width, least) in [(560.0_f32, 2), (820.0, 4), (1100.0, 6)] {
            let side = large_picture(width);
            // about what "Add these pieces" takes
            let buttons = width - LARGE_PAD - 160.0;
            let from = LARGE_PAD + large_words(width) + LARGE_PAD;
            let n = large_slots(buttons - LARGE_PAD - from, side);
            assert!(n >= least, "{width}: {n} pictures");
            let end = from + n as f32 * (side + LARGE_GAP) - LARGE_GAP;
            assert!(end <= buttons, "{width}: the pictures end at {end}, the buttons start at {buttons}");
            assert!(side >= 2.0 * LARGE_BUTTON - 4.0, "{width}: the row is as high as its buttons");
        }
        assert_eq!(large_slots(-20.0, 56.0), 1);
    }
}
