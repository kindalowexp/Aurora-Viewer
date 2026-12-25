//! The "Unsorted" inbox of the Outfit Studio (Aurora's own,
//! `world::outfit_studio::inbox`): the pieces the Studio could not place,
//! which the look shows with the accessories, one at a time with a large
//! picture in place of the wardrobe. A number key gives the piece its place
//! (1 Hair, 2 Top, 3 Bottom, 4 Combo, 5 Shoes, 6 Jewelry, 7 Accessories,
//! 8 Body, 9 Underwear, 0 Stockings, the user's own places by their
//! buttons), keeps it on this computer and shows the next one; Space or →
//! skips it, ← goes back, Escape closes the inbox. Try on wears the piece
//! to see it on the avatar, and its picture is dragged onto a place of the
//! look like a card, which gives it that place too.
//!
//! Which pieces wait is found over several frames: a pass goes through the
//! wardrobe's own list as it shows with no search and no filter
//! (`frame::wardrobe_list`), so that what the wardrobe leaves out is left
//! out here too, running the rules on each object's name and folders for
//! at most `BUDGET` a frame. Its result is kept until the wardrobe's list
//! is built again, and the pill that opens the inbox only reads it. The
//! inbox goes through the pieces the last pass found, in the wardrobe's
//! order, and keeps that order while each one gets its place.

use super::*;
use crate::keybinds::{Binding, Input, Mods};
use crate::world::outfit_studio::shelf::Shelf;
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// The inbox's icon: Tabler has no filled inbox.
const ICON: &str = "inbox";
/// The time a frame gives the pass that finds the unplaced pieces.
const BUDGET: Duration = Duration::from_millis(2);
/// How many items the pass reads between two looks at the clock.
const CHUNK: usize = 16;
/// The pill keeps its words while they take at most this share of the
/// filters' row; past it, its icon and the number, the words in its tip.
const PILL_SHARE: f32 = 0.34;
/// The fixed places in the order of their number keys.
const ORDER: [Place; 10] = [
    Place::Hair,
    Place::Top,
    Place::Bottom,
    Place::Dress,
    Place::Shoes,
    Place::Jewelry,
    Place::Accessories,
    Place::Body,
    Place::Underwear,
    Place::Stockings,
];
/// The number keys, 1 to 9 then 0, as they lie on the keyboard: the places
/// after the tenth are buttons only.
const DIGITS: usize = 10;
const HEADER: f32 = 28.0;
const GAP: f32 = 8.0;
const SMALL_GAP: f32 = 4.0;
/// A line of small text: the progress, the folder, what is known of the
/// piece, the heading of the places.
const LINE: f32 = 16.0;
const BAR: f32 = 6.0;
const NAV: f32 = 28.0;
const BUTTON_H: f32 = 30.0;
const BUTTON_GAP: f32 = 6.0;
const NAME_SIZE: f32 = 15.0;
/// The least side of a picture worth drawing.
const MIN_PICTURE: f32 = 64.0;
/// The words under the header show only while the picture keeps this side
/// beside them: the picture comes first.
const INTRO_FROM: f32 = 200.0;
/// From this width of the column on, the places stand three to a row.
const THREE_FROM: f32 = 440.0;

/// The inbox's session, kept in `State`.
#[derive(Default)]
pub(super) struct Inbox {
    /// Shown in place of the wardrobe.
    open: bool,
    /// The pieces are still to be taken from the last pass: `open` has no
    /// view of the frame.
    fresh: bool,
    /// The pieces it goes through, as the last pass found them when it
    /// opened.
    queue: Vec<Uuid>,
    /// The piece shown; `queue.len()` once every piece was seen.
    at: usize,
    /// How many pieces of the queue still wait, for the last screen: the
    /// data revision, the inventory generation and the boxes it was counted
    /// with.
    left: Option<(u64, u64, Arc<model::unpack::Index>, usize)>,
}

impl Inbox {
    fn present(&self, inv: &Inventory, index: usize) -> bool {
        self.queue.get(index).is_some_and(|id| inv.items.contains_key(id))
    }

    /// The piece shown, unless every piece was seen.
    fn piece(&self, inv: &Inventory) -> Option<Uuid> {
        self.queue.get(self.at).copied().filter(|id| inv.items.contains_key(id))
    }

    /// Passes over the pieces taken out of the inventory since.
    fn settle(&mut self, inv: &Inventory) {
        let at = model::inbox::first_from(self.at, self.queue.len(), |i| self.present(inv, i));
        self.at = at;
    }

    /// To the next piece, or back to the one before.
    fn go(&mut self, inv: &Inventory, forward: bool) {
        let len = self.queue.len();
        let at = if forward {
            model::inbox::forward(self.at, len, |i| self.present(inv, i))
        } else {
            model::inbox::backward(self.at, len, |i| self.present(inv, i))
        };
        self.at = at;
    }

    fn can_go_back(&self, inv: &Inventory) -> bool {
        let len = self.queue.len();
        model::inbox::backward(self.at, len, |i| self.present(inv, i)) != self.at.min(len)
    }

    /// The pieces of the queue that still wait, counted again once the
    /// data, the inventory or what is known of its boxes changed.
    fn left(&mut self, view: &View) -> usize {
        let key = (view.world.outfit_studio.revision(), view.inv().generation);
        let boxes = view.boxes();
        match &self.left {
            Some((revision, generation, seen, left)) if (*revision, *generation) == key && Arc::ptr_eq(seen, &boxes) => *left,
            _ => {
                let left = self.queue.iter().filter(|id| waits(view, None, **id)).count();
                self.left = Some((key.0, key.1, boxes, left));
                left
            }
        }
    }
}

/// The pass that finds the unplaced pieces, and what the last one found.
/// Kept beside the window's state rather than in it: `count` is asked
/// with the frame's view alone.
#[derive(Default)]
struct Scan {
    /// What the last finished pass found, in the wardrobe's order.
    found: Vec<Uuid>,
    /// The wardrobe's list the last finished pass read: a list built again
    /// starts another.
    read: Option<Arc<[Uuid]>>,
    pass: Option<Pass>,
}

/// A pass under way: its list, how far it got, what it found.
struct Pass {
    list: Arc<[Uuid]>,
    next: usize,
    found: Vec<Uuid>,
}

thread_local! {
    static SCAN: RefCell<Scan> = RefCell::new(Scan::default());
}

/// A place the inbox gives: one of the look, or a category of the user's
/// shown as a place of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    Place(Place),
    Own(CategoryId),
}

impl Choice {
    fn spot(&self) -> Spot {
        match self {
            Choice::Place(place) => Spot::Place(*place),
            Choice::Own(id) => Spot::Own(id.clone()),
        }
    }
}

/// A key the inbox reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    /// 1 to 9 and 10 for the 0 key: the place of that number.
    Digit(usize),
    Skip,
    Back,
    Done,
}

/// What a key or a button of the inbox asks.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Do {
    /// The place of this index of `choices`.
    Choose(usize),
    Skip,
    Back,
    Done,
    TryOn(Spot),
    TakeOff,
    /// Through the skipped pieces again, from the last screen.
    Again,
}

/// How many pieces wait in the inbox, as the last pass found them; those
/// taken out of the inventory since are left out.
pub(super) fn count(view: &View) -> usize {
    let inv = view.inv();
    SCAN.with_borrow(|scan| scan.found.iter().filter(|id| inv.items.contains_key(*id)).count())
}

/// Opens the inbox in place of the wardrobe, from its first piece.
pub(super) fn open(st: &mut State) {
    st.inbox = Inbox {
        open: true,
        fresh: true,
        ..Inbox::default()
    };
}

/// Whether the piece `id` waits in the inbox now
/// (`model::inbox::unplaced`), the cheap check first, then what `shelf` was
/// read with.
fn waits(view: &View, shelf: Option<&Shelf>, id: Uuid) -> bool {
    let Some(it) = view.inv().items.get(&id) else {
        return false;
    };
    let point = view.points.get(&id).copied();
    // a box is no piece to sort (`unpack`): the wardrobe's list holds those
    // still to unpack, and all of them while the user shows them
    let unplaced = || match shelf {
        Some(shelf) => shelf.fact(view.inv(), view.data, id, point).is_some_and(|f| f.unplaced),
        None => view.info(id).is_some_and(|info| model::inbox::unplaced(view.data, &info, point)),
    };
    model::inbox::may_be_unplaced(view.data, id, it.asset_type, (it.flags & 0xff) as u8, point)
        && unplaced()
        && !view.boxes().any_box(view.data, it)
}

/// The wardrobe's list when it was built with no search and no filter:
/// every piece the wardrobe shows, what it leaves out (the Library, the
/// Trash, the bridge, what the Studio hides) left out.
fn unfiltered(view: &View, st: &State) -> Option<Arc<[Uuid]>> {
    if !st.search.is_empty() || st.filter.any() {
        return None;
    }
    let ((_, _, key), list) = st.cache.as_ref()?;
    (*key == filter_key(st, view.data)).then(|| Arc::clone(list))
}

/// Carries the pass on for this frame's share of time; once the last one
/// is done, starts another from `list` if the wardrobe built it again.
/// True while a pass is under way.
fn step(view: &View, st: &State, list: Option<Arc<[Uuid]>>) -> bool {
    let shelf = st.reading.as_ref().and_then(|r| r.ahead.as_ref()).map(|a| &a.shelf);
    SCAN.with_borrow_mut(|scan| {
        if scan.pass.is_none()
            && let Some(list) = list
            && !scan.read.as_ref().is_some_and(|read| Arc::ptr_eq(read, &list))
        {
            scan.pass = Some(Pass {
                list,
                next: 0,
                found: Vec::new(),
            });
        }
        let Some(pass) = scan.pass.as_mut() else {
            return false;
        };
        let until = Instant::now() + BUDGET;
        while pass.next < pass.list.len() {
            let id = pass.list[pass.next];
            pass.next += 1;
            if waits(view, shelf, id) {
                pass.found.push(id);
            }
            if pass.next.is_multiple_of(CHUNK) && Instant::now() >= until {
                break;
            }
        }
        if pass.next < pass.list.len() {
            return true;
        }
        if let Some(done) = scan.pass.take() {
            scan.found = done.found;
            scan.read = Some(done.list);
        }
        false
    })
}

/// Takes a piece just given a place out of what the passes found, so that
/// the pill's count is right as soon as the inbox closes.
fn forget(id: Uuid) {
    SCAN.with_borrow_mut(|scan| {
        scan.found.retain(|f| *f != id);
        if let Some(pass) = scan.pass.as_mut() {
            pass.found.retain(|f| *f != id);
        }
    });
}

/// The pill that opens the inbox, at the end of the wardrobe's quick
/// filters while pieces wait (`filters::quick_row`): measured before the
/// filters, so that they leave it its room.
pub(super) struct Pill {
    count: usize,
    words: String,
    /// Its icon and the number alone, the words in its tip.
    compact: bool,
    width: f32,
}

/// The inbox's pill for this frame, `None` while no piece waits. Asked at
/// every frame the wardrobe's items show, it carries the pass on.
pub(super) fn pill(ui: &egui::Ui, view: &View, st: &State) -> Option<Pill> {
    if step(view, st, unfiltered(view, st)) {
        ui.ctx().request_repaint();
    }
    let count = count(view);
    if count == 0 {
        return None;
    }
    let words = aurora_i18n::tr!("outfit-studio-inbox-open", count = count);
    let full = widgets::action_button_fit(ui, ICON, &words);
    let compact = full > ui.available_width() * PILL_SHARE;
    let width = if compact {
        widgets::action_button_fit(ui, ICON, &count.to_string())
    } else {
        full
    };
    Some(Pill {
        count,
        words,
        compact,
        width,
    })
}

impl Pill {
    pub(super) fn width(&self) -> f32 {
        self.width
    }

    /// The pill, on the accent's wash: an action among the filters, not a
    /// filter. A click opens the inbox.
    pub(super) fn show(self, ui: &mut egui::Ui, p: &Palette, st: &mut State) {
        let label = if self.compact { self.count.to_string() } else { self.words.clone() };
        let tip = aurora_i18n::tr!("outfit-studio-inbox-open-tip");
        let tip = if self.compact {
            format!("{}\n{tip}", self.words)
        } else {
            tip.to_owned()
        };
        let resp = widgets::action_button(ui, p, ICON, &label, widgets::ActionKind::SoftAccent, Vec2::new(self.width, 26.0));
        if resp.on_hover_text(tip).clicked() {
            open(st);
        }
    }
}

/// The inbox in place of the wardrobe while it is open: false while it is
/// closed, and the wardrobe is drawn. Its keys are read before anything
/// is drawn, so that a focused button does not take Space too.
pub(super) fn show(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) -> bool {
    if !st.inbox.open {
        return false;
    }
    let ctx = ui.ctx().clone();
    let inv = view.inv();
    if std::mem::take(&mut st.inbox.fresh) {
        st.inbox.queue = SCAN.with_borrow(|scan| scan.found.iter().copied().filter(|id| inv.items.contains_key(id)).collect());
        st.inbox.at = 0;
        st.inbox.left = None;
    }
    st.inbox.settle(inv);
    let piece = st.inbox.piece(inv);
    let choices = choices(view.data);
    let claim = Claim {
        layer: ui.layer_id(),
        digits: if piece.is_some() { choices.len().min(DIGITS) } else { 0 },
        skip: piece.is_some(),
        back: st.inbox.can_go_back(inv),
        frame: frame_nr(&ctx),
    };
    ctx.data_mut(|d| d.insert_temp(claim_id(), claim));
    let pressed = if super::keys::active_in(&ctx, claim.layer) {
        take(&ctx, &claim)
    } else {
        None
    };
    let area = ui.available_rect_before_wrap();
    let clicked = match piece {
        Some(id) => piece_view(ui, p, view, st, out, area, id, &choices),
        None => finished(ui, p, view, st, area),
    };
    let asked = pressed
        .map(|key| match key {
            Key::Digit(n) => Do::Choose(n - 1),
            Key::Skip => Do::Skip,
            Key::Back => Do::Back,
            Key::Done => Do::Done,
        })
        .or(clicked);
    if let Some(what) = asked {
        apply(&ctx, view, st, out, piece, &choices, what);
    }
    ui.advance_cursor_after_rect(area);
    true
}

/// The places the inbox offers, in the order of their number keys: the
/// fixed places, then the user's own ones in the list's order.
fn choices(data: &Data) -> Vec<Choice> {
    ORDER
        .into_iter()
        .map(Choice::Place)
        .chain(data.categories.iter().filter(|c| c.place).map(|c| Choice::Own(c.id.clone())))
        .collect()
}

/// Does what a key or a button asked.
fn apply(ctx: &egui::Context, view: &View, st: &mut State, out: &mut Out, piece: Option<Uuid>, choices: &[Choice], what: Do) {
    let inv = view.inv();
    match what {
        Do::Choose(index) => {
            let (Some(id), Some(choice)) = (piece, choices.get(index)) else {
                return;
            };
            give(view, out, id, choice);
            forget(id);
            st.inbox.go(inv, true);
        }
        Do::Skip => st.inbox.go(inv, true),
        Do::Back => st.inbox.go(inv, false),
        Do::Done => close(ctx, st),
        Do::TryOn(spot) => {
            if let Some(id) = piece {
                act(view, out, Carried::Item(id), Some(spot), false);
            }
        }
        Do::TakeOff => {
            if let Some(id) = piece {
                act(view, out, Carried::Item(id), None, false);
            }
        }
        Do::Again => {
            st.inbox.queue.retain(|id| waits(view, None, *id));
            st.inbox.at = 0;
            st.inbox.left = None;
            st.inbox.settle(inv);
        }
    }
}

/// Gives the piece its place as the card menu's "Move to place" does
/// (`menus::place_menu`): a place of the look by hand, or a category of the
/// user's shown as a place of its own, out of any other such category it
/// was put in by hand. The line under the board says where it went.
fn give(view: &View, out: &mut Out, id: Uuid, choice: &Choice) {
    let data = view.data;
    match choice {
        Choice::Place(place) => out.edits.push(Edit::Place(id, Some(*place))),
        Choice::Own(category) => {
            out.edits.push(Edit::Place(id, None));
            // `board::own_place` shows it on the first own place it was put
            // in by hand, so the others are left
            let own_by_hand: Vec<CategoryId> = data
                .items
                .get(&id)
                .map(|m| {
                    data.categories
                        .iter()
                        .filter(|c| c.place && &c.id != category && m.categories.contains(&c.id))
                        .map(|c| c.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            for old in own_by_hand {
                out.edits.push(Edit::Category(id, old, false));
            }
            out.edits.push(Edit::Category(id, category.clone(), true));
        }
    }
    let place = view.spot_label(&choice.spot());
    out.message = Some((
        aurora_i18n::tr!("outfit-studio-msg-moved", name = view.name(id), place = place),
        false,
    ));
}

/// Back to the wardrobe; what was sorted stays sorted.
fn close(ctx: &egui::Context, st: &mut State) {
    st.inbox = Inbox::default();
    ctx.data_mut(|d| d.remove::<Claim>(claim_id()));
}

/// One piece: the header, how far the inbox got, the picture as large as
/// the column leaves it, the name, the folder and what is known of the
/// piece, Back, Try on and Skip, then a button per place with its number
/// key. The picture shrinks first when the column is short.
#[allow(clippy::too_many_arguments)]
fn piece_view(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    area: Rect,
    id: Uuid,
    choices: &[Choice],
) -> Option<Do> {
    let mut clicked = None;
    let data = view.data;
    let w = area.width();
    let cx = area.center().x;
    let info = view.info(id);
    let point = view.points.get(&id).copied();
    let worn = view.worn_set.contains(&id);
    let name = view.name(id);
    // a piece already given a place (gone back to, or dropped on the look
    // meanwhile) shows that place lit; another, the places its folder names
    let sorted = info.as_ref().is_some_and(|it| !model::inbox::unplaced(data, it, point));
    let chosen = if sorted { view.spot(id) } else { None };
    let hints = match &info {
        Some(it) if !sorted => model::inbox::hints(data, it, point),
        _ => Vec::new(),
    };
    let status = status_line(view, info.as_ref(), point, chosen.as_ref(), &hints);
    let folders = info.as_ref().map(|it| folder_path(&it.folders)).unwrap_or_default();
    let total = st.inbox.queue.len();
    let at = (st.inbox.at + 1).min(total);
    let back = st.inbox.can_go_back(view.inv());

    // what the picture leaves room for, measured first
    let cols = if w >= THREE_FROM { 3 } else { 2 };
    let rows = choices.len().div_ceil(cols);
    let grid_h = (rows as f32 * (BUTTON_H + BUTTON_GAP) - BUTTON_GAP).max(0.0);
    let name_text = text(ui, name, egui::FontId::proportional(NAME_SIZE), p.ink, w, 2, true);
    let lines = usize::from(!folders.is_empty()) + usize::from(status.is_some());
    let fixed = HEADER
        + GAP
        + LINE
        + SMALL_GAP
        + BAR
        + GAP
        + name_text.size().y
        + lines as f32 * (SMALL_GAP + LINE)
        + GAP
        + NAV
        + GAP
        + LINE
        + SMALL_GAP
        + grid_h;
    let intro_text = text(
        ui,
        aurora_i18n::tr!("outfit-studio-inbox-intro").to_owned(),
        egui::FontId::proportional(11.5),
        p.muted,
        w,
        3,
        false,
    );
    let intro_h = intro_text.size().y + GAP;
    let room = area.height() - fixed - GAP;
    let with_intro = room - intro_h >= INTRO_FROM;
    let side = (if with_intro { room - intro_h } else { room }).min(w);
    let side = if side >= MIN_PICTURE { side.floor() } else { 0.0 };

    let header = Rect::from_min_size(area.min, Vec2::new(w, HEADER));
    if header_row(ui, p, header) {
        clicked = Some(Do::Done);
    }
    let mut y = header.bottom() + GAP;
    if with_intro {
        ui.painter().galley(pos2(area.left(), y), intro_text, p.muted);
        y += intro_h;
    }
    let progress = text(
        ui,
        aurora_i18n::tr!("outfit-studio-inbox-progress", at = at, total = total),
        egui::FontId::proportional(12.0),
        p.ink,
        w,
        1,
        false,
    );
    ui.painter()
        .galley(pos2(area.left(), y + (LINE - progress.size().y) / 2.0), progress, p.ink);
    y += LINE + SMALL_GAP;
    let bar = Rect::from_min_size(pos2(area.left(), y), Vec2::new(w, BAR));
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar), |ui| {
        widgets::progress(ui, p, "outfit_studio_inbox_progress", at as f32 / total.max(1) as f32, w, "", None);
    });
    y = bar.bottom() + GAP;

    if side > 0.0 {
        let pic = Rect::from_min_size(pos2(cx - side / 2.0, y), Vec2::splat(side));
        picture(ui, p, view, st, out, pic, id, worn);
        y = pic.bottom() + GAP;
    }

    let name_h = name_text.size().y;
    ui.painter().galley(pos2(cx, y), name_text, p.ink);
    y += name_h;
    if !folders.is_empty() {
        y += SMALL_GAP;
        icon_line(ui, "folder-filled", &folders, cx, y, w, p.muted, p.muted);
        y += LINE;
    }
    if let Some((icon, words)) = &status {
        y += SMALL_GAP;
        let ink = if chosen.is_some() { p.ink } else { p.muted };
        icon_line(ui, icon, words, cx, y, w, ink, p.violet_light);
        y += LINE;
    }
    y += GAP;

    let nav = Rect::from_min_size(pos2(area.left(), y), Vec2::new(w, NAV));
    if let Some(what) = nav_row(ui, p, view, nav, id, worn, back) {
        clicked = Some(what);
    }
    y = nav.bottom() + GAP;
    let heading = text(
        ui,
        aurora_i18n::tr!("outfit-studio-inbox-where").to_owned(),
        egui::FontId::new(11.5, crate::ui::fonts::semibold(ui.ctx())),
        p.muted,
        w,
        1,
        false,
    );
    ui.painter()
        .galley(pos2(area.left(), y + (LINE - heading.size().y) / 2.0), heading, p.muted);
    y += LINE + SMALL_GAP;
    let grid = Rect::from_min_size(pos2(area.left(), y), Vec2::new(w, grid_h));
    if let Some(index) = place_grid(ui, p, view, grid, choices, cols, chosen.as_ref(), &hints) {
        clicked = Some(Do::Choose(index));
    }
    clicked
}

/// The piece's picture, or its placeholder, on the panel's face; worn, the
/// wardrobe's round check. Dragged onto a place of the look like a card,
/// its menu on the right button (`menus::item`).
#[allow(clippy::too_many_arguments)]
fn picture(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, pic: Rect, id: Uuid, worn: bool) {
    let resp = ui
        .interact(pic, egui::Id::unique(("outfit_studio_inbox_picture", id)), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Grab);
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(pic, radius, p.panel);
    match item_picture(st, view, id) {
        Some(t) => {
            paint_cover(ui, pic.shrink(2.0), t);
            extra_icons::corner(ui, p, view, id, pic.shrink(2.0), false);
        }
        None => placeholder::paint(ui, p, pic.shrink(2.0), view.name_ref(id), view.glyph(id, p)),
    }
    if worn {
        let badge = Rect::from_center_size(pic.right_top() + Vec2::new(-16.0, 16.0), Vec2::splat(22.0));
        ui.painter().circle_filled(badge.center(), 11.0, p.violet);
        paint_glyph(ui, "check", badge.shrink(4.0), p.on_accent);
    }
    if resp.drag_started() {
        // worn, dropped between the places it stays on, as from the board
        egui::DragAndDrop::set_payload(
            ui.ctx(),
            Carry {
                what: Carried::Item(id),
                from_board: worn,
            },
        );
    }
    let resp = resp.on_hover_text(aurora_i18n::tr!("outfit-studio-inbox-picture-tip"));
    item_menu(&resp, p, view, st, out, id);
}

/// The inbox's name and Done (Escape), which closes it. True on a click.
fn header_row(ui: &mut egui::Ui, p: &Palette, rect: Rect) -> bool {
    paint_glyph(
        ui,
        ICON,
        Rect::from_min_size(pos2(rect.left(), rect.center().y - 9.0), Vec2::splat(18.0)),
        p.violet_light,
    );
    let esc = shown("Escape");
    let label = aurora_i18n::tr!("outfit-studio-inbox-done");
    let icon = "circle-check-filled";
    let width = widgets::action_button_keyed_content(ui, icon, label, Some(&esc)) + widgets::KEYED_PAD;
    let button = Rect::from_min_size(pos2(rect.right() - width, rect.center().y - 13.0), Vec2::new(width, 26.0));
    let title = text(
        ui,
        aurora_i18n::tr!("outfit-studio-inbox-title").to_owned(),
        egui::FontId::new(13.5, crate::ui::fonts::semibold(ui.ctx())),
        p.ink,
        button.left() - rect.left() - 34.0,
        1,
        false,
    );
    ui.painter()
        .galley(pos2(rect.left() + 26.0, rect.center().y - title.size().y / 2.0), title, p.ink);
    let tip = format!("{} ({})", aurora_i18n::tr!("outfit-studio-inbox-done-tip"), esc.label());
    keyed_at(ui, p, button, icon, label, widgets::ActionKind::Flat, true, Some(&esc))
        .on_hover_text(tip)
        .clicked()
}

/// Back (←), Try on or Take off, and Skip (Space or →), sharing the row:
/// each its content's width and a share of what is left. Too narrow for
/// their words, Back and Skip keep their icons and keys.
fn nav_row(ui: &mut egui::Ui, p: &Palette, view: &View, rect: Rect, id: Uuid, worn: bool, back: bool) -> Option<Do> {
    let left_key = shown("ArrowLeft");
    let right_key = shown("ArrowRight");
    let space = shown("Space");
    let (try_icon, try_label, try_tip, try_do) = if worn {
        ("circle-x-filled", aurora_i18n::tr!("outfit-studio-take-off"), "", Some(Do::TakeOff))
    } else {
        (
            "shirt-filled",
            aurora_i18n::tr!("outfit-studio-inbox-try"),
            aurora_i18n::tr!("outfit-studio-inbox-try-tip"),
            view.spot(id).map(Do::TryOn),
        )
    };
    let back_icon = "player-track-prev-filled";
    let skip_icon = "player-track-next-filled";
    let fit =
        |icon: &str, label: &str, key: Option<&Binding>| widgets::action_button_keyed_content(ui, icon, label, key) + widgets::KEYED_PAD;
    let room = rect.width() - 2.0 * BUTTON_GAP;
    let mut labels = [
        aurora_i18n::tr!("outfit-studio-inbox-back"),
        try_label,
        aurora_i18n::tr!("outfit-studio-inbox-skip"),
    ];
    let widths = |labels: &[&str; 3]| {
        [
            fit(back_icon, labels[0], Some(&left_key)),
            fit(try_icon, labels[1], None),
            fit(skip_icon, labels[2], Some(&right_key)),
        ]
    };
    let mut fits = widths(&labels);
    if fits.iter().sum::<f32>() > room {
        labels[0] = "";
        labels[2] = "";
        fits = widths(&labels);
    }
    let extra = ((room - fits.iter().sum::<f32>()) / 3.0).max(0.0);
    let mut x = rect.left();
    let mut cell = |width: f32| {
        let r = Rect::from_min_size(pos2(x, rect.top()), Vec2::new((width + extra).floor(), rect.height()));
        x = r.right() + BUTTON_GAP;
        r
    };
    let (back_rect, try_rect, skip_rect) = (cell(fits[0]), cell(fits[1]), cell(fits[2]));
    let mut clicked = None;
    let tip = format!("{} ({})", aurora_i18n::tr!("outfit-studio-inbox-back-tip"), left_key.label());
    let resp = keyed_at(
        ui,
        p,
        back_rect,
        back_icon,
        labels[0],
        widgets::ActionKind::Flat,
        back,
        Some(&left_key),
    );
    if resp.on_hover_text(tip).clicked() {
        clicked = Some(Do::Back);
    }
    let resp = keyed_at(
        ui,
        p,
        try_rect,
        try_icon,
        labels[1],
        widgets::ActionKind::Flat,
        try_do.is_some(),
        None,
    );
    let resp = if try_tip.is_empty() { resp } else { resp.on_hover_text(try_tip) };
    if resp.clicked() {
        clicked = try_do;
    }
    let tip = format!(
        "{} ({}, {})",
        aurora_i18n::tr!("outfit-studio-inbox-skip-tip"),
        space.label(),
        right_key.label()
    );
    let resp = keyed_at(
        ui,
        p,
        skip_rect,
        skip_icon,
        labels[2],
        widgets::ActionKind::Flat,
        true,
        Some(&right_key),
    );
    if resp.on_hover_text(tip).clicked() {
        clicked = Some(Do::Skip);
    }
    clicked
}

/// A button per place, `cols` to a row, each with its number key (the
/// first ten): the place the piece has now lit, else the places its
/// folder names. Returns the index of the one clicked.
#[allow(clippy::too_many_arguments)]
fn place_grid(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    rect: Rect,
    choices: &[Choice],
    cols: usize,
    chosen: Option<&Spot>,
    hints: &[Place],
) -> Option<usize> {
    let cols = cols.max(1);
    let cell_w = ((rect.width() - (cols - 1) as f32 * BUTTON_GAP) / cols as f32).floor();
    let mut picked = None;
    for (index, choice) in choices.iter().enumerate() {
        let (row, col) = (index / cols, index % cols);
        let r = Rect::from_min_size(
            pos2(
                rect.left() + col as f32 * (cell_w + BUTTON_GAP),
                rect.top() + row as f32 * (BUTTON_H + BUTTON_GAP),
            ),
            Vec2::new(cell_w, BUTTON_H),
        );
        let spot = choice.spot();
        let lit = match chosen {
            Some(now) => *now == spot,
            None => matches!(choice, Choice::Place(place) if hints.contains(place)),
        };
        let key = digit_key(index);
        let icon = spot_icon(&spot);
        let name = view.spot_label(&spot);
        let label = fit_label(ui, &name, icon, key.as_ref(), cell_w);
        let kind = if lit {
            widgets::ActionKind::SoftAccent
        } else {
            widgets::ActionKind::Flat
        };
        let tip = aurora_i18n::tr!("outfit-studio-inbox-place-tip", place = name);
        let tip = match &key {
            Some(key) => format!("{tip} ({})", key.label()),
            None => tip,
        };
        if keyed_at(ui, p, r, icon, &label, kind, true, key.as_ref())
            .on_hover_text(tip)
            .clicked()
        {
            picked = Some(index);
        }
    }
    picked
}

/// The last screen: all sorted, or how many were skipped and a way
/// through them again; Done.
fn finished(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, area: Rect) -> Option<Do> {
    let mut clicked = None;
    let w = area.width();
    let cx = area.center().x;
    let header = Rect::from_min_size(area.min, Vec2::new(w, HEADER));
    if header_row(ui, p, header) {
        clicked = Some(Do::Done);
    }
    let left = st.inbox.left(view);
    let title = text(
        ui,
        aurora_i18n::tr!("outfit-studio-inbox-done-title").to_owned(),
        egui::FontId::new(15.0, crate::ui::fonts::semibold(ui.ctx())),
        p.ink,
        w,
        1,
        true,
    );
    let words = if left == 0 {
        aurora_i18n::tr!("outfit-studio-inbox-done-all").to_owned()
    } else {
        aurora_i18n::tr!("outfit-studio-inbox-done-skipped", count = left)
    };
    let body = text(ui, words, egui::FontId::proportional(12.0), p.muted, w - 24.0, 4, true);
    let again = aurora_i18n::tr!("outfit-studio-inbox-again");
    let done = aurora_i18n::tr!("outfit-studio-inbox-done");
    let again_w = widgets::action_button_fit(ui, "player-skip-back-filled", again).min(w);
    let done_w = widgets::action_button_fit(ui, "circle-check-filled", done).min(w);
    let icon = 44.0;
    let buttons = if left > 0 { 2.0 * NAV + BUTTON_GAP } else { NAV };
    let block = icon + GAP + title.size().y + SMALL_GAP + body.size().y + 2.0 * GAP + buttons;
    let mut y = header.bottom() + ((area.bottom() - header.bottom() - block) / 2.0).max(GAP);
    let glyph = if left == 0 { "confetti-filled" } else { "circle-check-filled" };
    paint_glyph(
        ui,
        glyph,
        Rect::from_center_size(pos2(cx, y + icon / 2.0), Vec2::splat(icon)),
        p.violet_light,
    );
    y += icon + GAP;
    let title_h = title.size().y;
    ui.painter().galley(pos2(cx, y), title, p.ink);
    y += title_h + SMALL_GAP;
    let body_h = body.size().y;
    ui.painter().galley(pos2(cx, y), body, p.muted);
    y += body_h + 2.0 * GAP;
    if left > 0 {
        let r = Rect::from_min_size(pos2(cx - again_w / 2.0, y), Vec2::new(again_w, NAV));
        if keyed_at(
            ui,
            p,
            r,
            "player-skip-back-filled",
            again,
            widgets::ActionKind::SoftAccent,
            true,
            None,
        )
        .clicked()
        {
            clicked = Some(Do::Again);
        }
        y = r.bottom() + BUTTON_GAP;
    }
    let r = Rect::from_min_size(pos2(cx - done_w / 2.0, y), Vec2::new(done_w, NAV));
    let tip = aurora_i18n::tr!("outfit-studio-inbox-done-tip");
    if keyed_at(ui, p, r, "circle-check-filled", done, widgets::ActionKind::Flat, true, None)
        .on_hover_text(tip)
        .clicked()
    {
        clicked = Some(Do::Done);
    }
    clicked
}

/// The line under the name and folder: the place a sorted piece has now,
/// else the places its folder names, else the point it attaches to.
fn status_line(
    view: &View,
    info: Option<&ItemInfo>,
    point: Option<u8>,
    chosen: Option<&Spot>,
    hints: &[Place],
) -> Option<(&'static str, String)> {
    if let Some(spot) = chosen {
        return Some((
            spot_icon(spot),
            aurora_i18n::tr!("outfit-studio-inbox-now-on", place = view.spot_label(spot)),
        ));
    }
    if !hints.is_empty() {
        let places = hints.iter().map(|place| place_label(*place)).collect::<Vec<_>>().join(", ");
        return Some(("sparkles-filled", aurora_i18n::tr!("outfit-studio-inbox-hint", places = places)));
    }
    let point = point
        .filter(|at| *at != 0)
        .or_else(|| info.and_then(ItemInfo::saved_point).filter(|at| *at != 0))?;
    Some((
        "map-pin-filled",
        aurora_i18n::tr!("outfit-studio-inbox-point", point = point_label(view.world, point)),
    ))
}

/// "Store › Product": the item's folders from the outer one in, as
/// `ItemInfo::folders` keeps them nearest first.
fn folder_path(folders: &[String]) -> String {
    folders.iter().rev().map(String::as_str).collect::<Vec<_>>().join(" › ")
}

/// A line of small text after its icon, centred on `cx`, cut to `width`.
#[allow(clippy::too_many_arguments)]
fn icon_line(ui: &egui::Ui, icon: &str, words: &str, cx: f32, top: f32, width: f32, ink: egui::Color32, tint: egui::Color32) {
    let galley = text(ui, words.to_owned(), egui::FontId::proportional(11.5), ink, width - 20.0, 1, false);
    let left = cx - (20.0 + galley.size().x) / 2.0;
    paint_glyph(
        ui,
        icon,
        Rect::from_min_size(pos2(left, top + (LINE - 14.0) / 2.0), Vec2::splat(14.0)),
        tint,
    );
    let at = pos2(left + 20.0, top + (LINE - galley.size().y) / 2.0);
    ui.painter().galley(at, galley, ink);
}

/// `words` laid out at most `width` wide on at most `rows` rows, cut with
/// "…"; `centred`, each row is centred on the point it is painted at.
fn text(
    ui: &egui::Ui,
    words: String,
    font: egui::FontId,
    color: egui::Color32,
    width: f32,
    rows: usize,
    centred: bool,
) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(words, font, color, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    if centred {
        job.halign = egui::Align::Center;
    }
    ui.painter().layout_job(job)
}

/// `widgets::action_button_keyed` on `rect`.
#[allow(clippy::too_many_arguments)]
fn keyed_at(
    ui: &mut egui::Ui,
    p: &Palette,
    rect: Rect,
    icon: &str,
    label: &str,
    kind: widgets::ActionKind,
    enabled: bool,
    key: Option<&Binding>,
) -> egui::Response {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        widgets::action_button_keyed(ui, p, icon, label, kind, rect.size(), enabled, key)
    })
    .inner
}

/// `label` cut with "…" until a button `width` wide holds it beside its
/// icon and keys (a long name of the user's own place).
fn fit_label(ui: &egui::Ui, label: &str, icon: &str, key: Option<&Binding>, width: f32) -> String {
    let fits = |words: &str| widgets::action_button_keyed_content(ui, icon, words, key) + widgets::KEYED_PAD <= width;
    if fits(label) {
        return label.to_owned();
    }
    let mut chars: Vec<char> = label.chars().collect();
    while chars.pop().is_some() {
        let cut = format!("{}…", chars.iter().collect::<String>().trim_end());
        if fits(&cut) {
            return cut;
        }
    }
    String::new()
}

/// A key made only to be shown, named as the user reads it on the
/// keyboard: the digits by the number row, the others by their codes,
/// which `Binding::label` and the keycaps translate (`keys::shown`).
fn shown(key: &str) -> Binding {
    Binding {
        input: Input::Key(key.to_owned()),
        ctrl: false,
        shift: false,
        alt: false,
    }
}

/// The number key of the place at `index` of `choices`: 1 to 9, then 0.
fn digit_key(index: usize) -> Option<Binding> {
    (index < DIGITS).then(|| shown(&((index + 1) % 10).to_string()))
}

/// The keys the open inbox takes, as it said on the last frame it was
/// drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Claim {
    layer: egui::LayerId,
    /// How many number keys give a place: none while no piece shows.
    digits: usize,
    /// A piece shows: Space and → move on.
    skip: bool,
    /// There is a piece before: ← goes back.
    back: bool,
    frame: u64,
}

impl Claim {
    fn takes(&self, key: Key) -> bool {
        match key {
            Key::Digit(n) => (1..=self.digits).contains(&n),
            Key::Skip => self.skip,
            Key::Back => self.back,
            Key::Done => true,
        }
    }
}

fn claim_id() -> egui::Id {
    egui::Id::unique("outfit_studio_inbox_keys")
}

fn frame_nr(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT)
}

/// The inbox's key of an egui press, with no modifier.
fn key_of(key: egui::Key) -> Option<Key> {
    use egui::Key as K;
    Some(match key {
        K::Num1 => Key::Digit(1),
        K::Num2 => Key::Digit(2),
        K::Num3 => Key::Digit(3),
        K::Num4 => Key::Digit(4),
        K::Num5 => Key::Digit(5),
        K::Num6 => Key::Digit(6),
        K::Num7 => Key::Digit(7),
        K::Num8 => Key::Digit(8),
        K::Num9 => Key::Digit(9),
        K::Num0 => Key::Digit(10),
        K::Space | K::ArrowRight => Key::Skip,
        K::ArrowLeft => Key::Back,
        K::Escape => Key::Done,
        _ => return None,
    })
}

/// The same key from the app's winit press (`takes_key`): the number row
/// and the keypad by their place.
fn key_of_code(code: winit::keyboard::KeyCode) -> Option<Key> {
    use winit::keyboard::KeyCode as C;
    Some(match code {
        C::Digit1 | C::Numpad1 => Key::Digit(1),
        C::Digit2 | C::Numpad2 => Key::Digit(2),
        C::Digit3 | C::Numpad3 => Key::Digit(3),
        C::Digit4 | C::Numpad4 => Key::Digit(4),
        C::Digit5 | C::Numpad5 => Key::Digit(5),
        C::Digit6 | C::Numpad6 => Key::Digit(6),
        C::Digit7 | C::Numpad7 => Key::Digit(7),
        C::Digit8 | C::Numpad8 => Key::Digit(8),
        C::Digit9 | C::Numpad9 => Key::Digit(9),
        C::Digit0 | C::Numpad0 => Key::Digit(10),
        C::Space | C::ArrowRight => Key::Skip,
        C::ArrowLeft => Key::Back,
        C::Escape => Key::Done,
        _ => return None,
    })
}

/// The number row read by its place, as the Studio's camera keys
/// (`keys::pressed_key`): 1 to 0 on a layout whose row types other
/// characters (AZERTY's & é ").
fn by_place(key: egui::Key, physical: Option<egui::Key>) -> egui::Key {
    match physical {
        Some(digit) if matches!(key_of(digit), Some(Key::Digit(_))) => digit,
        _ => key,
    }
}

/// Whether the open inbox takes this press, asked by the app before the
/// world's bindings, the gestures and the nearby chat see it
/// (`keys::takes_key`): the number keys that give a place, the arrows,
/// Space and Escape, under the rule of the Studio's other keys
/// (`keys::active_in`). The inbox reads the same press on its next frame.
pub(super) fn takes_key(ctx: &egui::Context, code: winit::keyboard::KeyCode, mods: Mods) -> bool {
    if mods.ctrl || mods.shift || mods.alt {
        return false;
    }
    let Some(key) = key_of_code(code) else {
        return false;
    };
    let Some(claim) = ctx.data(|d| d.get_temp::<Claim>(claim_id())) else {
        return false;
    };
    claim.frame + 1 >= frame_nr(ctx) && claim.takes(key) && super::keys::active_in(ctx, claim.layer)
}

/// Removes this frame's presses of the keys the inbox takes from egui's
/// input, so that no other part of the window acts on them too, and gives
/// the first one. A held key's repeats are taken and do nothing: one
/// press, one piece.
fn take(ctx: &egui::Context, claim: &Claim) -> Option<Key> {
    ctx.input_mut(|i| {
        let mut first = None;
        i.events.retain(|event| {
            let egui::Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if modifiers.alt || modifiers.ctrl || modifiers.shift || modifiers.command || modifiers.mac_cmd {
                return true;
            }
            let Some(pressed) = key_of(by_place(*key, *physical_key)) else {
                return true;
            };
            if !claim.takes(pressed) {
                return true;
            }
            if !*repeat && first.is_none() {
                first = Some(pressed);
            }
            false
        });
        first
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Key as K;

    #[test]
    fn the_number_keys_give_the_places_in_order() {
        let list = choices(&Data::default());
        assert_eq!(
            list,
            [
                Place::Hair,
                Place::Top,
                Place::Bottom,
                Place::Dress,
                Place::Shoes,
                Place::Jewelry,
                Place::Accessories,
                Place::Body,
                Place::Underwear,
                Place::Stockings,
            ]
            .map(Choice::Place)
        );
        // 1 is the first, 0 the tenth
        assert_eq!(key_of(K::Num1), Some(Key::Digit(1)));
        assert_eq!(list[0], Choice::Place(Place::Hair));
        assert_eq!(key_of(K::Num4), Some(Key::Digit(4)));
        assert_eq!(list[3], Choice::Place(Place::Dress));
        assert_eq!(key_of(K::Num8), Some(Key::Digit(8)));
        assert_eq!(list[7], Choice::Place(Place::Body));
        assert_eq!(key_of(K::Num0), Some(Key::Digit(10)));
        assert_eq!(list[9], Choice::Place(Place::Stockings));
        for (index, digit) in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"].into_iter().enumerate() {
            let key = digit_key(index).expect("a key for each of the first ten places");
            assert_eq!(key.input, Input::Key(digit.to_string()));
        }
    }

    #[test]
    fn the_own_places_follow_the_fixed_ones() {
        let mut data = Data::default();
        let makeup = data.add_category("Makeup", None).expect("a category");
        let party = data.add_category("Party", None).expect("a category");
        let nails = data.add_category("Nails", None).expect("a category");
        data.set_category_place(&makeup, true);
        data.set_category_place(&nails, true);
        let list = choices(&data);
        assert_eq!(list.len(), 12, "a category that is no place of its own is not offered");
        assert_eq!(&list[10..], &[Choice::Own(makeup), Choice::Own(nails)][..]);
        assert!(!list.contains(&Choice::Own(party)));
        assert!(digit_key(10).is_none(), "the places after the tenth are buttons only");
    }

    #[test]
    fn the_inbox_reads_its_keys() {
        let digits = [
            K::Num1,
            K::Num2,
            K::Num3,
            K::Num4,
            K::Num5,
            K::Num6,
            K::Num7,
            K::Num8,
            K::Num9,
            K::Num0,
        ];
        for (n, key) in digits.into_iter().enumerate() {
            assert_eq!(key_of(key), Some(Key::Digit(n + 1)));
        }
        assert_eq!(key_of(K::Space), Some(Key::Skip));
        assert_eq!(key_of(K::ArrowRight), Some(Key::Skip));
        assert_eq!(key_of(K::ArrowLeft), Some(Key::Back));
        assert_eq!(key_of(K::Escape), Some(Key::Done));
        assert_eq!(key_of(K::ArrowUp), None);
        assert_eq!(key_of(K::A), None);
        // the number row by its place: AZERTY's 3 key types a quote
        assert_eq!(by_place(K::Quote, Some(K::Num3)), K::Num3);
        assert_eq!(by_place(K::Space, Some(K::Space)), K::Space);
        assert_eq!(by_place(K::Escape, None), K::Escape);
        assert_eq!(by_place(K::Z, Some(K::W)), K::Z, "letters by what they type");
    }

    #[test]
    fn the_app_and_the_frame_read_the_same_keys() {
        use winit::keyboard::KeyCode as C;
        let pairs = [
            (C::Digit1, K::Num1),
            (C::Digit2, K::Num2),
            (C::Digit3, K::Num3),
            (C::Digit4, K::Num4),
            (C::Digit5, K::Num5),
            (C::Digit6, K::Num6),
            (C::Digit7, K::Num7),
            (C::Digit8, K::Num8),
            (C::Digit9, K::Num9),
            (C::Digit0, K::Num0),
            (C::Space, K::Space),
            (C::ArrowRight, K::ArrowRight),
            (C::ArrowLeft, K::ArrowLeft),
            (C::ArrowUp, K::ArrowUp),
            (C::Escape, K::Escape),
            (C::KeyW, K::W),
        ];
        for (code, key) in pairs {
            assert_eq!(key_of_code(code), key_of(key), "{code:?}");
        }
        assert_eq!(key_of_code(C::Numpad4), Some(Key::Digit(4)), "the keypad too");
        assert_eq!(key_of_code(C::Numpad0), Some(Key::Digit(10)));
    }

    #[test]
    fn the_inbox_takes_only_what_it_can_do_now() {
        let claim = Claim {
            layer: egui::LayerId::new(egui::Order::Middle, egui::Id::unique(WINDOW)),
            digits: 8,
            skip: true,
            back: false,
            frame: 0,
        };
        assert!(claim.takes(Key::Digit(1)));
        assert!(claim.takes(Key::Digit(8)));
        assert!(!claim.takes(Key::Digit(9)), "no ninth place: 9 stays the world's");
        assert!(claim.takes(Key::Skip));
        assert!(!claim.takes(Key::Back), "the first piece: ← still turns the avatar");
        assert!(claim.takes(Key::Done));
        // the last screen: the camera's 1 to 3 work again, ← goes back
        let done = Claim {
            digits: 0,
            skip: false,
            back: true,
            ..claim
        };
        assert!(!done.takes(Key::Digit(1)));
        assert!(!done.takes(Key::Skip));
        assert!(done.takes(Key::Back));
        assert!(done.takes(Key::Done));
    }

    #[test]
    fn a_folder_path_reads_from_the_outer_folder_in() {
        assert_eq!(folder_path(&["Product".into(), "Store".into()]), "Store › Product");
        assert_eq!(folder_path(&["Product".into()]), "Product");
        assert_eq!(folder_path(&[]), "");
    }
}
