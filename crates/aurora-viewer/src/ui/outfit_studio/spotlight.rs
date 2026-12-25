//! The middle of the Studio's look. The piece the pointer rests on, a
//! picture of the board or a card of the wardrobe, or the one that just came
//! on, shown big: its picture, its whole name, its place, how often it was
//! worn, and buttons to take it off (or wear it), take its picture and make
//! it a favourite. Nothing in focus: the whole look at a glance, the saved
//! look it is with that look's picture, the pictures of the worn pieces, how
//! many pieces on how many places, and how to use the board. Aurora's own
//! (`world::outfit_studio::spotlight`).

use super::*;
use crate::world::outfit_studio::spotlight::{Arrival, LookMatch};
use std::time::Duration;

/// How long the pointer rests on a picture or a card before the middle
/// shows it: a pointer crossing the board on its way changes nothing.
const REST: f64 = 0.3;
/// How long the item stays once the pointer left it, so that its buttons
/// can be reached.
const HOLD: f64 = 2.5;
/// How long an item that just came on stays.
const PUT_ON_HOLD: f64 = 8.0;
/// The cross-fade from one item to another, in seconds.
const FADE: f64 = 0.18;
/// The summary is made again at most this often while only the inventory
/// changes (while it loads, the generation moves many times a second).
const SUMMARY_EVERY: f64 = 2.0;
const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const HEADER: f32 = 22.0;
const BUTTON_H: f32 = 28.0;
const BUTTON_GAP: f32 = 6.0;
/// The least width the buttons take when they are stacked under a small
/// picture.
const BUTTONS_MIN: f32 = 160.0;
/// The least side of a picture worth drawing.
const MIN_PICTURE: f32 = 64.0;
/// The pictures of the mosaic: up to six, and four at least while the look
/// has that many pieces, the ones without a picture filling in.
const MOSAIC_MAX: usize = 6;
const MOSAIC_MIN: usize = 4;
const CELL_GAP: f32 = 6.0;
const NAME_SIZE: f32 = 15.0;

/// Why the middle shows an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    /// The pointer rested on its picture or card.
    Pointer,
    /// It just came on.
    PutOn,
    /// Clicked in the mosaic: kept until another takes its place.
    Picked,
}

#[derive(Clone, Copy, Debug)]
struct Shown {
    item: Uuid,
    why: Why,
    /// The last time it held the pointer, came on or was picked.
    at: f64,
    /// Worn when it got the middle, or since: once it comes off, the middle
    /// shows the whole look again.
    worn: bool,
}

/// One frame, as `Focus::step` reads it.
#[derive(Clone, Copy, Debug)]
struct Moment {
    now: f64,
    frame: u64,
    /// A card or an inventory item is carried: nothing changes meanwhile.
    dragging: bool,
    /// The pointer is over the middle itself.
    inside: bool,
    /// A menu is open: the one of the item's picture keeps its item.
    menu: bool,
}

/// What the middle shows, and what it needs to know from one frame to the
/// next.
#[derive(Default)]
pub(super) struct Focus {
    /// The picture or card under the pointer: its item, the last frame it
    /// was seen on, and since when the pointer rests on it.
    under: Option<(Uuid, u64, f64)>,
    shown: Option<Shown>,
    /// The worn items as last seen, to tell what comes on, and how many
    /// times they changed.
    worn: Option<HashSet<Uuid>>,
    worn_rev: u64,
    /// The item shown (none: the summary) and since when, for the fade.
    face: (Option<Uuid>, f64),
    summary: Option<Summary>,
    /// The last frame the middle was on screen (`in_sight`).
    drawn: Option<u64>,
}

/// The whole look at a glance, made again when the outfit or the Studio's
/// data changes.
struct Summary {
    /// (worn revision, data revision) it was made for.
    key: (u64, u64),
    generation: u64,
    at: f64,
    /// The pieces in the mosaic's order (`spotlight::mosaic`): the body,
    /// alphas and HUDs left out.
    pieces: Vec<Uuid>,
    /// Every item on the board, the body's included, and the places they fill.
    count: usize,
    places: usize,
    look: Option<LookMatch>,
}

impl Focus {
    /// The pointer is on `item`'s picture on the board or on its wardrobe
    /// card (`preview::item_tooltip`).
    pub(super) fn hover(&mut self, resp: &egui::Response, item: Uuid) {
        if resp.hovered() {
            let frame = resp.ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT);
            self.note_hover(item, frame, resp.ctx.input(|i| i.time));
        }
    }

    /// Whether the middle is on screen, where the piece under the pointer
    /// shows big: its preview then leaves its own picture out.
    pub(super) fn in_sight(&self, ctx: &egui::Context) -> bool {
        let frame = ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT);
        self.drawn.is_some_and(|drawn| drawn + 1 >= frame)
    }

    fn note_hover(&mut self, item: Uuid, frame: u64, now: f64) {
        let since = match self.under {
            Some((was, seen, since)) if was == item && seen + 1 >= frame => since,
            _ => now,
        };
        self.under = Some((item, frame, since));
    }

    fn pick(&mut self, item: Uuid, worn: bool, now: f64) {
        self.shown = Some(Shown {
            item,
            why: Why::Picked,
            at: now,
            worn,
        });
    }

    /// What came on since the outfit was last seen; a first look at it
    /// brings nothing, as nothing is known of before. While a wear is on its
    /// way the outfit changes link by link: it is read once it has landed,
    /// so that a look worn whole is a look and not a run of pieces.
    fn watch(&mut self, view: &View) -> Arrival {
        if view.busy {
            return Arrival::Nothing;
        }
        let changed = self
            .worn
            .as_ref()
            .is_none_or(|before| before.len() != view.worn_set.len() || view.worn.iter().any(|w| !before.contains(&w.item)));
        if !changed {
            return Arrival::Nothing;
        }
        let came = self
            .worn
            .as_ref()
            .map(|before| model::spotlight::came_on(before, view.worn.iter().map(|w| w.item)));
        self.worn = Some(view.worn_set.clone());
        self.worn_rev += 1;
        let Some(came) = came else {
            return Arrival::Nothing;
        };
        // the side panel's switches put alphas and HUDs back on: not a piece
        // to show
        model::spotlight::arrival(&came, |id| {
            !view.pinned.contains(&id)
                && view
                    .spot(id)
                    .is_some_and(|spot| !matches!(spot, Spot::Place(Place::Alpha | Place::Hud)))
        })
    }

    /// Moves the focus on for one frame: what came on, the pointer's rest,
    /// the hold running out, the item taken off or gone. Gives how long
    /// until the next change, for a repaint then.
    fn step(&mut self, at: Moment, arrival: Arrival, worn: &HashSet<Uuid>, exists: impl Fn(Uuid) -> bool) -> Option<f64> {
        let now = at.now;
        match arrival {
            Arrival::Piece(item) => {
                self.shown = Some(Shown {
                    item,
                    why: Why::PutOn,
                    at: now,
                    worn: true,
                });
            }
            // a whole look came on: it, rather than a piece of the last one
            Arrival::Look => {
                if self.shown.is_some_and(|s| s.why != Why::Pointer) {
                    self.shown = None;
                }
            }
            Arrival::Nothing => {}
        }
        let mut wake: Option<f64> = None;
        if let Some((item, seen, since)) = self.under
            && seen + 1 >= at.frame
            && !at.dragging
            && exists(item)
        {
            let rested = now - since;
            if let Some(s) = self.shown.as_mut().filter(|s| s.item == item) {
                s.at = now;
            } else if rested >= REST {
                self.shown = Some(Shown {
                    item,
                    why: Why::Pointer,
                    at: now,
                    worn: worn.contains(&item),
                });
            } else {
                wake = Some(REST - rested);
            }
        }
        if (at.inside || at.dragging || at.menu)
            && let Some(s) = self.shown.as_mut()
        {
            s.at = now;
        }
        if let Some(mut s) = self.shown {
            let on = worn.contains(&s.item);
            if !exists(s.item) || (s.worn && !on) {
                self.shown = None;
            } else {
                s.worn |= on;
                let hold = match s.why {
                    Why::Pointer => HOLD,
                    Why::PutOn => PUT_ON_HOLD,
                    Why::Picked => f64::INFINITY,
                };
                let left = hold - (now - s.at);
                if left <= 0.0 {
                    self.shown = None;
                } else {
                    self.shown = Some(s);
                    if left.is_finite() {
                        wake = Some(wake.map_or(left, |w| w.min(left)));
                    }
                }
            }
        }
        wake
    }
}

/// The middle of the look, inside `rect` only (`board_panel` gives it the
/// room between the two columns of places).
pub(super) fn panel(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, rect: Rect) {
    let ctx = ui.ctx().clone();
    let time = ui.input(|i| i.time);
    let moment = Moment {
        now: time,
        frame: ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT),
        dragging: egui::DragAndDrop::has_any_payload(&ctx),
        inside: ui.rect_contains_pointer(rect),
        menu: egui::Popup::is_any_open(&ctx),
    };
    st.spotlight.drawn = Some(moment.frame);
    let arrival = st.spotlight.watch(view);
    if let Some(after) = st
        .spotlight
        .step(moment, arrival, view.worn_set, |id| view.inv().items.contains_key(&id))
    {
        ctx.request_repaint_after(Duration::from_secs_f64(after.max(0.01)));
    }
    let shown = st.spotlight.shown;
    let radius = ui.visuals().window_corner_radius;
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, radius, p.field);
    if shown.is_some_and(|s| s.why == Why::PutOn) {
        painter.rect_stroke(rect, radius, egui::Stroke::new(1.5, p.violet), egui::StrokeKind::Inside);
    }
    let area = rect.shrink(PAD);
    if area.width() < MIN_PICTURE || area.height() < MIN_PICTURE {
        return;
    }
    let key = shown.map(|s| s.item);
    if st.spotlight.face.0 != key {
        st.spotlight.face = (key, time);
    }
    let fade = ((time - st.spotlight.face.1) / FADE).clamp(0.0, 1.0) as f32;
    if fade < 1.0 {
        ctx.request_repaint();
    }
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("outfit_studio_spotlight").max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.multiply_opacity(fade);
    match shown {
        Some(s) => item_view(&mut child, p, view, st, out, area, s),
        None => summary(&mut child, p, view, st, out, area, time),
    }
}

/// A button under the item.
struct Button {
    icon: &'static str,
    label: &'static str,
    tip: String,
    enabled: bool,
    does: Does,
}

#[derive(Clone)]
enum Does {
    TakeOff,
    Wear(Spot),
    Photo(Place),
    Favorite(bool),
}

/// What can be done with the item: take it off as its picture on the board
/// can (a body part only gives way to another, the bridge never comes off),
/// or wear it on its place as its card does; take its picture while it is
/// worn, as its menu can; make it a favourite or no longer.
fn buttons(view: &View, item: Uuid, worn: bool, favorite: bool) -> Vec<Button> {
    let info = view.info(item);
    let mut list = Vec::new();
    if worn {
        if info.as_ref().is_some_and(|it| !it.is_bodypart()) && !view.pinned.contains(&item) {
            list.push(Button {
                icon: "circle-x-filled",
                label: aurora_i18n::tr!("outfit-studio-take-off"),
                tip: aurora_i18n::tr!("outfit-studio-spotlight-take-off-tip").to_string(),
                enabled: true,
                does: Does::TakeOff,
            });
        }
    } else if let Some(spot) = view.spot(item) {
        list.push(Button {
            icon: "shirt-filled",
            label: aurora_i18n::tr!("outfit-studio-wear"),
            tip: aurora_i18n::tr!("outfit-studio-spotlight-wear-tip", place = view.spot_label(&spot)),
            enabled: true,
            does: Does::Wear(spot),
        });
    }
    if let Some(it) = &info {
        let place = board::place_of(view.data, it, view.points.get(&item).copied()).0;
        let tip = if worn {
            aurora_i18n::tr!("outfit-studio-spotlight-photo-tip")
        } else {
            aurora_i18n::tr!("outfit-studio-spotlight-photo-off")
        };
        list.push(Button {
            icon: "camera-filled",
            label: aurora_i18n::tr!("outfit-studio-spotlight-photo"),
            tip: tip.to_string(),
            enabled: worn && !view.pics.photo_busy,
            does: Does::Photo(place),
        });
    }
    let tip = if favorite {
        aurora_i18n::tr!("outfit-studio-spotlight-favorite-remove")
    } else {
        aurora_i18n::tr!("outfit-studio-spotlight-favorite-add")
    };
    list.push(Button {
        icon: if favorite { "star-filled" } else { "star" },
        label: aurora_i18n::tr!("outfit-studio-favorite"),
        tip: tip.to_string(),
        enabled: true,
        does: Does::Favorite(!favorite),
    });
    list
}

/// The item in focus: a bar saying why it is there, with the cross that
/// goes back to the whole look; its picture as large as the middle allows
/// (dragged like its picture on the board, its menu on the right button);
/// its name, place and how often it was worn; its buttons. The whole is
/// centred in the middle's height.
fn item_view(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, area: Rect, shown: Shown) {
    let item = shown.item;
    let w = area.width();
    let cx = area.center().x;
    let worn = view.worn_set.contains(&item);
    let (name, version) = variants::names(view, item);
    let meta = view.data.items.get(&item);
    let favorite = meta.is_some_and(|m| m.favorite);
    let list = buttons(view, item, worn, favorite);
    let fits: Vec<f32> = list.iter().map(|b| widgets::action_button_fit(ui, b.icon, b.label)).collect();
    let need = fits.iter().sum::<f32>() + BUTTON_GAP * fits.len().saturating_sub(1) as f32;
    let in_row = need <= w;
    let buttons_h = match list.len() {
        0 => 0.0,
        _ if in_row => BUTTON_H,
        n => n as f32 * (BUTTON_H + BUTTON_GAP) - BUTTON_GAP,
    };
    let spot = view.spot(item);
    let point = view.points.get(&item).copied().unwrap_or(0);
    let name_text = text(ui, name.clone(), NAME_SIZE, p.ink, w, 3, true);
    let version_text = version.map(|version| text(ui, version, 11.5, p.muted, w, 1, true));
    let place_text = spot.as_ref().map(|spot| {
        let mut label = view.spot_label(spot);
        if point != 0 {
            label = format!("{label} · {}", point_label(view.world, point));
        }
        text(ui, label, 12.0, p.ink, w - 22.0, 1, false)
    });
    let worn_text = preview::worn_line(meta, worn, super::now()).map(|line| text(ui, line, 11.5, p.muted, w, 1, true));
    let text_h = name_text.size().y
        + version_text.as_ref().map_or(0.0, |g| 2.0 + g.size().y)
        + place_text.as_ref().map_or(0.0, |g| 4.0 + g.size().y.max(16.0))
        + worn_text.as_ref().map_or(0.0, |g| 2.0 + g.size().y);
    let fixed = HEADER + GAP + text_h + GAP + buttons_h;
    let side = (area.height() - fixed - GAP).min(w);
    let side = if side >= MIN_PICTURE { side } else { 0.0 };
    let used = fixed + if side > 0.0 { side + GAP } else { 0.0 };
    let mut y = area.top() + ((area.height() - used) / 2.0).max(0.0);

    let header = Rect::from_min_size(pos2(area.left(), y), Vec2::new(w, HEADER));
    let (icon, label) = match (shown.why, worn) {
        (Why::PutOn, _) => ("sparkles-filled", aurora_i18n::tr!("outfit-studio-spotlight-put-on")),
        (_, true) => ("check", aurora_i18n::tr!("outfit-studio-spotlight-worn")),
        (_, false) => ("hanger-2-filled", aurora_i18n::tr!("outfit-studio-spotlight-not-worn")),
    };
    bar(ui, p, header, icon, label, 26.0);
    let close = Rect::from_min_size(pos2(header.right() - 20.0, header.center().y - 10.0), Vec2::splat(20.0));
    let closed = ui
        .scope_builder(egui::UiBuilder::new().max_rect(close), |ui| {
            widgets::icon_button(ui, p, "x", aurora_i18n::tr!("outfit-studio-spotlight-close"), true)
        })
        .inner;
    if closed {
        st.spotlight.shown = None;
    }
    y = header.bottom() + GAP;

    if side > 0.0 {
        let pic = Rect::from_min_size(pos2(cx - side / 2.0, y), Vec2::splat(side));
        let resp = ui.interact(
            pic,
            egui::Id::unique(("outfit_studio_spotlight_picture", item)),
            Sense::click_and_drag(),
        );
        let radius = ui.visuals().widgets.inactive.corner_radius;
        ui.painter()
            .rect_filled(pic, radius, if resp.hovered() { p.raised } else { p.panel });
        if board_layout::paint_piece(ui, p, view, st, pic.shrink(2.0), item, &name) {
            extra_icons::corner(ui, p, view, item, pic.shrink(2.0), false);
        }
        // the marks of the wardrobe's cards: worn, favourite, HUD…
        cards::badges(ui, p, view, item, pic.shrink(2.0));
        if resp.hovered() && !egui::DragAndDrop::has_any_payload(ui.ctx()) {
            ui.painter().rect_stroke(
                pic,
                radius,
                egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.55)),
                egui::StrokeKind::Inside,
            );
        }
        if resp.drag_started() {
            // a worn piece dragged back to the wardrobe comes off, as from the board
            egui::DragAndDrop::set_payload(
                ui.ctx(),
                Carry {
                    what: Carried::Item(item),
                    from_board: worn,
                },
            );
        }
        item_menu(&resp, p, view, st, out, item);
        y = pic.bottom() + GAP;
    }

    let name_h = name_text.size().y;
    ui.painter().galley(pos2(cx, y), name_text, p.ink);
    y += name_h;
    if let Some(galley) = version_text {
        y += 2.0;
        let h = galley.size().y;
        ui.painter().galley(pos2(cx, y), galley, p.muted);
        y += h;
    }
    if let (Some(spot), Some(galley)) = (&spot, place_text) {
        y += 4.0;
        let row = galley.size().y.max(16.0);
        let left = cx - (22.0 + galley.size().x) / 2.0;
        paint_glyph(
            ui,
            spot_icon(spot),
            Rect::from_min_size(pos2(left, y + (row - 16.0) / 2.0), Vec2::splat(16.0)),
            p.violet_light,
        );
        let at = pos2(left + 22.0, y + (row - galley.size().y) / 2.0);
        ui.painter().galley(at, galley, p.ink);
        y += row;
    }
    if let Some(galley) = worn_text {
        y += 2.0;
        let h = galley.size().y;
        ui.painter().galley(pos2(cx, y), galley, p.muted);
        y += h;
    }
    y += GAP;

    if list.is_empty() {
        return;
    }
    // as wide as the picture: in a row each button keeps the width of its
    // label and they share what is left; stacked, they take the block's width
    let widest = fits.iter().copied().fold(0.0, f32::max);
    let block = if side > 0.0 {
        side.max(if in_row { need } else { BUTTONS_MIN.max(widest) }).min(w)
    } else {
        w
    };
    let left = cx - block / 2.0;
    let extra = if in_row { (block - need).max(0.0) / list.len() as f32 } else { 0.0 };
    let mut x = left;
    let mut clicked = None;
    for (i, (b, fit)) in list.iter().zip(&fits).enumerate() {
        let r = if in_row {
            let r = Rect::from_min_size(pos2(x, y), Vec2::new(fit + extra, BUTTON_H));
            x = r.right() + BUTTON_GAP;
            r
        } else {
            Rect::from_min_size(pos2(left, y + i as f32 * (BUTTON_H + BUTTON_GAP)), Vec2::new(block, BUTTON_H))
        };
        let resp = ui
            .scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                widgets::action_button_if(ui, p, b.icon, b.label, widgets::ActionKind::Flat, r.size(), b.enabled)
            })
            .inner;
        // a greyed button says why in its own tooltip
        if resp.on_hover_text(b.tip.as_str()).on_disabled_hover_text(b.tip.as_str()).clicked() {
            clicked = Some((b.does.clone(), r));
        }
    }
    // a product's card is put on as a click on it in the wardrobe does: whole,
    // its panel under the button when there is something to choose
    if let Some((Does::Wear(_), at)) = &clicked
        && variants::click(ui, view, st, out, item, *at)
    {
        return;
    }
    match clicked.map(|(does, _)| does) {
        Some(Does::TakeOff) => act(view, out, Carried::Item(item), None, false),
        Some(Does::Wear(spot)) => act(view, out, Carried::Item(item), Some(spot), false),
        Some(Does::Photo(place)) => out.requests.push(Request::Photo { item, place }),
        Some(Does::Favorite(on)) => out.edits.push(Edit::Favorite(item, on)),
        None => {}
    }
}

/// The summary, made again when the outfit or the Studio's data changed,
/// and at most every `SUMMARY_EVERY` while only the inventory changes.
fn refresh(view: &View, focus: &mut Focus, now: f64) {
    let key = (focus.worn_rev, view.world.outfit_studio.revision());
    let generation = view.inv().generation;
    if focus
        .summary
        .as_ref()
        .is_some_and(|s| s.key == key && (s.generation == generation || now - s.at < SUMMARY_EVERY))
    {
        return;
    }
    let places = view.places();
    let own = view.own();
    let count = places
        .iter()
        .filter(|(place, _)| place.on_board())
        .map(|(_, items)| items.len())
        .sum::<usize>()
        + own.iter().map(|(_, items)| items.len()).sum::<usize>();
    let filled = places.iter().filter(|(place, items)| place.on_board() && !items.is_empty()).count()
        + own.iter().filter(|(_, items)| !items.is_empty()).count();
    // the places that tell the look first; the user's own places after the
    // shoes and the stockings, then the underwear, mostly under the clothes,
    // jewellery and accessories last
    let mut groups: Vec<Vec<Uuid>> = [Place::Dress, Place::Top, Place::Bottom, Place::Hair, Place::Shoes, Place::Stockings]
        .iter()
        .filter_map(|place| places.get(place).cloned())
        .collect();
    groups.extend(own.iter().map(|(_, items)| items.clone()));
    groups.extend(
        [Place::Underwear, Place::Jewelry, Place::Accessories]
            .iter()
            .filter_map(|place| places.get(place).cloned()),
    );
    let pieces = model::spotlight::mosaic(&groups);
    let look = matching_look(view, &pieces);
    focus.summary = Some(Summary {
        key,
        generation,
        at: now,
        pieces,
        count,
        places: filled,
        look,
    });
}

/// The saved look of My Outfits the worn pieces are (`spotlight::matching_look`),
/// each read as the Looks tab reads it (`inventory::outfit_contents`); the
/// base outfit the Current Outfit links to (`appearance::base`) first, so
/// that it wins a tie with a copy of itself.
fn matching_look(view: &View, pieces: &[Uuid]) -> Option<LookMatch> {
    if pieces.is_empty() {
        return None;
    }
    let inv = view.inv();
    let set: HashSet<Uuid> = pieces.iter().copied().collect();
    let mut folders: Vec<Uuid> = super::looks(inv).into_iter().map(|(id, _)| id).collect();
    if let Some(base) = appearance::base(inv)
        && let Some(at) = folders.iter().position(|f| *f == base)
    {
        folders.remove(at);
        folders.insert(0, base);
    }
    let looks: Vec<(Uuid, Vec<Uuid>)> = folders
        .into_iter()
        .map(|folder| (folder, studio_inv::outfit_contents(inv, folder)))
        .collect();
    // what the look may hold without its being worn: the body, alphas, HUDs
    // and the bridge; worn, they are on the board but no piece
    model::spotlight::matching_look(&looks, &set, |id| {
        if view.pinned.contains(&id) || view.worn_set.contains(&id) {
            return true;
        }
        view.info(id)
            .is_none_or(|it| matches!(board::place_of(view.data, &it, None).0, Place::Body | Place::Alpha | Place::Hud))
    })
}

/// The whole look: what it is (the saved look's name, else how many pieces
/// on how many places), the saved look's picture, the mosaic of the pieces'
/// pictures in the room left, how to use the board.
fn summary(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, area: Rect, now: f64) {
    refresh(view, &mut st.spotlight, now);
    let Some((pieces, count, places, look)) = st.spotlight.summary.as_ref().map(|s| (s.pieces.clone(), s.count, s.places, s.look)) else {
        return;
    };
    let w = area.width();
    let cx = area.center().x;
    let hint = text(
        ui,
        aurora_i18n::tr!("outfit-studio-spotlight-hint").to_string(),
        11.5,
        p.muted,
        w,
        4,
        true,
    );
    if count == 0 {
        let side = (w.min(area.height()) * 0.3).clamp(32.0, 72.0);
        let title = text(
            ui,
            aurora_i18n::tr!("outfit-studio-spotlight-empty").to_string(),
            NAME_SIZE,
            p.ink,
            w,
            2,
            true,
        );
        let used = side + GAP + title.size().y + GAP + hint.size().y;
        let mut y = area.top() + ((area.height() - used) / 2.0).max(0.0);
        paint_glyph(
            ui,
            "hanger-2-filled",
            Rect::from_min_size(pos2(cx - side / 2.0, y), Vec2::splat(side)),
            p.muted,
        );
        y += side + GAP;
        let title_h = title.size().y;
        ui.painter().galley(pos2(cx, y), title, p.ink);
        ui.painter().galley(pos2(cx, y + title_h + GAP), hint, p.muted);
        return;
    }
    let tally = format!(
        "{} · {}",
        aurora_i18n::tr!("outfit-studio-spotlight-pieces", count = count),
        aurora_i18n::tr!("outfit-studio-spotlight-places", count = places)
    );
    let (kicker, title, notes) = match look {
        Some(found) => {
            let all = if found.extra == 0 {
                aurora_i18n::tr!("outfit-studio-spotlight-look-all").to_string()
            } else {
                aurora_i18n::tr!("outfit-studio-spotlight-look-extra", count = found.extra)
            };
            (
                aurora_i18n::tr!("outfit-studio-spotlight-saved-look"),
                view.name(found.look),
                vec![tally, all],
            )
        }
        None => (aurora_i18n::tr!("outfit-studio-spotlight-wearing"), tally, Vec::new()),
    };
    let title = text(ui, title, NAME_SIZE, p.ink, w, 2, true);
    let notes: Vec<Arc<egui::Galley>> = notes.into_iter().map(|line| text(ui, line, 11.5, p.muted, w, 1, true)).collect();
    let hero = look.and_then(|found| look_picture(st, view, found.look));
    // the pieces with a picture first, then as many without as make four
    let mut cells_list: Vec<(Uuid, Option<&egui::TextureHandle>)> = Vec::new();
    let mut plain: Vec<Uuid> = Vec::new();
    for id in &pieces {
        if cells_list.len() >= MOSAIC_MAX {
            break;
        }
        match item_picture(st, view, *id) {
            Some(t) => cells_list.push((*id, Some(t))),
            None => plain.push(*id),
        }
    }
    let least = MOSAIC_MIN.min(pieces.len());
    cells_list.extend(plain.into_iter().take(least.saturating_sub(cells_list.len())).map(|id| (id, None)));

    let notes_h: f32 = notes.iter().map(|g| 2.0 + g.size().y).sum();
    let fixed = HEADER + 4.0 + title.size().y + notes_h + GAP + hint.size().y;
    let room = (area.height() - fixed - GAP).max(0.0);
    let hero_side = if hero.is_some() && room.min(w) >= MIN_PICTURE {
        room.min(w)
    } else {
        0.0
    };
    let rest = if hero_side > 0.0 { room - hero_side - GAP } else { room };
    let mosaic = mosaic_layout(cells_list.len(), w, rest);
    let mosaic_h = mosaic.map_or(0.0, |(_, _, rows, side)| rows as f32 * (side + CELL_GAP) - CELL_GAP);
    let used = fixed + if hero_side > 0.0 { hero_side + GAP } else { 0.0 } + if mosaic.is_some() { mosaic_h + GAP } else { 0.0 };
    let mut y = area.top() + ((area.height() - used) / 2.0).max(0.0);

    bar(
        ui,
        p,
        Rect::from_min_size(pos2(area.left(), y), Vec2::new(w, HEADER)),
        "Inv_LookFolderOpen",
        kicker,
        0.0,
    );
    y += HEADER + 4.0;
    let title_h = title.size().y;
    ui.painter().galley(pos2(cx, y), title, p.ink);
    y += title_h;
    for note in notes {
        y += 2.0;
        let h = note.size().y;
        ui.painter().galley(pos2(cx, y), note, p.muted);
        y += h;
    }
    y += GAP;
    if let Some(t) = hero.filter(|_| hero_side > 0.0) {
        let pic = Rect::from_min_size(pos2(cx - hero_side / 2.0, y), Vec2::splat(hero_side));
        ui.painter().rect_filled(pic, ui.visuals().widgets.inactive.corner_radius, p.panel);
        paint_cover(ui, pic.shrink(2.0), t);
        y = pic.bottom() + GAP;
    }
    if let Some((shown, cols, rows, side)) = mosaic {
        let mut picked = None;
        for (i, (id, picture)) in cells_list.iter().take(shown).enumerate() {
            let (row, col) = (i / cols, i % cols);
            // the last row, when short, centred under the others
            let in_row = if row + 1 == rows { shown - row * cols } else { cols };
            let row_w = in_row as f32 * (side + CELL_GAP) - CELL_GAP;
            let left = cx - row_w / 2.0;
            let cell = Rect::from_min_size(
                pos2(left + col as f32 * (side + CELL_GAP), y + row as f32 * (side + CELL_GAP)),
                Vec2::splat(side),
            );
            if piece(ui, p, view, st, out, cell, *id, *picture) {
                picked = Some(*id);
            }
        }
        if let Some(id) = picked {
            st.spotlight.pick(id, view.worn_set.contains(&id), now);
        }
        y += mosaic_h + GAP;
    }
    ui.painter().galley(pos2(cx, y), hint, p.muted);
}

/// One picture of the mosaic: a click shows the piece big, the right
/// button opens its menu. True when clicked.
#[allow(clippy::too_many_arguments)]
fn piece(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    out: &mut Out,
    rect: Rect,
    id: Uuid,
    picture: Option<&egui::TextureHandle>,
) -> bool {
    let resp = ui
        .interact(rect, egui::Id::unique(("outfit_studio_spotlight_piece", id)), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter()
        .rect_filled(rect, radius, if resp.hovered() { p.raised } else { p.panel });
    let name = view.name(id);
    let pic = rect.shrink(2.0);
    match picture {
        Some(t) => paint_cover(ui, pic, t),
        None => {
            // the brand only where it reads whole (`board_layout::BRAND_FROM`)
            let brand = if pic.width() >= board_layout::BRAND_FROM {
                name.as_str()
            } else {
                ""
            };
            placeholder::paint(ui, p, pic, brand, view.glyph(id, p));
        }
    }
    cards::badges(ui, p, view, id, pic);
    if board_layout::wants_band(picture.is_some(), resp.hovered(), pic.width()) {
        board_layout::name_band(ui, p, pic, &name);
    } else if picture.is_some() {
        extra_icons::corner(ui, p, view, id, pic, false);
    }
    if resp.hovered() {
        ui.painter()
            .rect_stroke(rect, radius, egui::Stroke::new(1.5, p.violet_light), egui::StrokeKind::Inside);
    }
    let resp = resp.on_hover_text(format!("{name}\n{}", aurora_i18n::tr!("outfit-studio-spotlight-piece-tip")));
    let clicked = resp.clicked();
    item_menu(&resp, p, view, st, out, id);
    clicked
}

/// A bar at the top of the middle: the icon, then `label` muted; `room`
/// points at its right end are left for a button.
fn bar(ui: &egui::Ui, p: &Palette, rect: Rect, icon: &str, label: &str, room: f32) {
    paint_glyph(
        ui,
        icon,
        Rect::from_min_size(pos2(rect.left(), rect.center().y - 8.0), Vec2::splat(16.0)),
        p.violet_light,
    );
    let galley = text(ui, label.to_string(), 12.0, p.muted, rect.width() - 22.0 - room, 1, false);
    let at = pos2(rect.left() + 22.0, rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, p.muted);
}

/// `text` laid out at most `width` wide on at most `rows` rows, cut with
/// "…"; `centred`, each row is centred on the point it is painted at.
fn text(ui: &egui::Ui, text: String, size: f32, color: egui::Color32, width: f32, rows: usize, centred: bool) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple(text, egui::FontId::proportional(size), color, width.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.overflow_character = Some('…');
    if centred {
        job.halign = egui::Align::Center;
    }
    ui.painter().layout_job(job)
}

/// The mosaic of `count` pictures in `width` × `height`: how many show,
/// in how many columns and rows, and their side; fewer pictures when the
/// cells would be smaller than `MIN_PICTURE`, none when even one would.
fn mosaic_layout(count: usize, width: f32, height: f32) -> Option<(usize, usize, usize, f32)> {
    (1..=count).rev().find_map(|shown| {
        let (cols, rows, side) = cells(shown, width, height, CELL_GAP);
        (side >= MIN_PICTURE).then_some((shown, cols, rows, side))
    })
}

/// The columns, rows and side of `count` square cells in `width` ×
/// `height`, `gap` apart: the layout that gives the largest cells.
fn cells(count: usize, width: f32, height: f32, gap: f32) -> (usize, usize, f32) {
    let count = count.max(1);
    let mut best = (1, count, 0.0);
    for cols in 1..=count {
        let rows = count.div_ceil(cols);
        let across = (width - gap * (cols - 1) as f32) / cols as f32;
        let down = (height - gap * (rows - 1) as f32) / rows as f32;
        let side = across.min(down);
        if side > best.2 {
            best = (cols, rows, side);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn at(now: f64, frame: u64) -> Moment {
        Moment {
            now,
            frame,
            dragging: false,
            inside: false,
            menu: false,
        }
    }

    fn worn(ids: &[u128]) -> HashSet<Uuid> {
        ids.iter().map(|n| id(*n)).collect()
    }

    fn any(_: Uuid) -> bool {
        true
    }

    #[test]
    fn a_picture_the_pointer_rests_on_is_shown_and_kept_a_moment() {
        let mut f = Focus::default();
        let on = worn(&[1]);
        f.note_hover(id(1), 1, 0.0);
        assert!(
            f.step(at(0.0, 1), Arrival::Nothing, &on, any).is_some(),
            "a repaint when the rest is over"
        );
        assert!(f.shown.is_none(), "a pointer crossing it shows nothing");
        f.note_hover(id(1), 2, REST);
        f.step(at(REST, 2), Arrival::Nothing, &on, any);
        assert_eq!(f.shown.map(|s| (s.item, s.why)), Some((id(1), Why::Pointer)));
        f.step(at(REST + HOLD - 0.1, 10), Arrival::Nothing, &on, any);
        assert_eq!(f.shown.map(|s| s.item), Some(id(1)), "kept a moment once the pointer left");
        f.step(at(REST + HOLD + 0.1, 11), Arrival::Nothing, &on, any);
        assert!(f.shown.is_none(), "then the whole look again");
    }

    #[test]
    fn the_item_stays_while_the_pointer_is_on_the_middle() {
        let mut f = Focus::default();
        let on = worn(&[1]);
        f.step(at(0.0, 1), Arrival::Piece(id(1)), &on, any);
        let mut inside = at(PUT_ON_HOLD * 3.0, 50);
        inside.inside = true;
        f.step(inside, Arrival::Nothing, &on, any);
        assert_eq!(f.shown.map(|s| (s.item, s.why)), Some((id(1), Why::PutOn)));
    }

    #[test]
    fn an_item_put_on_is_shown_until_it_comes_off_or_a_look_comes_on() {
        let mut f = Focus::default();
        f.step(at(0.0, 1), Arrival::Piece(id(2)), &worn(&[1, 2]), any);
        assert_eq!(f.shown.map(|s| s.why), Some(Why::PutOn));
        f.step(at(1.0, 2), Arrival::Nothing, &worn(&[1]), any);
        assert!(f.shown.is_none(), "taken off: the whole look again");
        f.step(at(2.0, 3), Arrival::Piece(id(3)), &worn(&[1, 3]), any);
        f.step(at(3.0, 4), Arrival::Look, &worn(&[1, 3, 4, 5, 6, 7]), any);
        assert!(f.shown.is_none(), "a look came on: the look");
        f.step(at(4.0, 5), Arrival::Piece(id(4)), &worn(&[4]), any);
        f.step(at(4.0 + PUT_ON_HOLD + 0.1, 6), Arrival::Nothing, &worn(&[4]), any);
        assert!(f.shown.is_none(), "shown for a while only");
    }

    #[test]
    fn a_card_not_worn_is_shown_and_a_pick_stays_until_another() {
        let mut f = Focus::default();
        f.note_hover(id(9), 1, 0.0);
        f.step(at(0.0, 1), Arrival::Nothing, &worn(&[]), any);
        f.note_hover(id(9), 2, 1.0);
        f.step(at(1.0, 2), Arrival::Nothing, &worn(&[]), any);
        assert_eq!(
            f.shown.map(|s| (s.item, s.worn)),
            Some((id(9), false)),
            "a wardrobe card not worn shows too"
        );
        f.pick(id(1), true, 2.0);
        f.step(at(1000.0, 10), Arrival::Nothing, &worn(&[1]), any);
        assert_eq!(f.shown.map(|s| s.item), Some(id(1)), "a pick does not run out");
        let mut carried = at(1001.0, 11);
        carried.dragging = true;
        f.note_hover(id(5), 11, 990.0);
        f.step(carried, Arrival::Nothing, &worn(&[1, 5]), any);
        assert_eq!(f.shown.map(|s| s.item), Some(id(1)), "nothing changes while a card is carried");
        f.step(at(1002.0, 20), Arrival::Nothing, &worn(&[1, 5]), |i| i != id(1));
        assert!(f.shown.is_none(), "gone from the inventory");
    }

    #[test]
    fn the_pointer_coming_back_rests_anew() {
        let mut f = Focus::default();
        f.note_hover(id(1), 1, 0.0);
        f.note_hover(id(1), 9, 5.0);
        assert_eq!(f.under, Some((id(1), 9, 5.0)), "seen again after a gap: a new rest");
        f.note_hover(id(1), 10, 5.1);
        assert_eq!(f.under, Some((id(1), 10, 5.0)), "the same rest");
    }

    #[test]
    fn the_cells_are_as_large_as_the_room_allows() {
        assert_eq!(cells(4, 300.0, 300.0, 0.0), (2, 2, 150.0));
        assert_eq!(cells(1, 200.0, 500.0, 6.0), (1, 1, 200.0));
        let (cols, rows, side) = cells(6, 280.0, 600.0, 6.0);
        assert_eq!((cols, rows), (2, 3), "a tall middle: two columns");
        assert!((side - 137.0).abs() < 0.01, "{side}");
        assert_eq!(
            mosaic_layout(6, 200.0, 70.0).map(|(shown, ..)| shown),
            Some(2),
            "fewer pictures rather than small ones"
        );
        assert_eq!(mosaic_layout(3, 200.0, 40.0), None);
        assert_eq!(mosaic_layout(0, 200.0, 400.0), None);
    }
}
