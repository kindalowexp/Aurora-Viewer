//! The Studio's side panel (`side_panel`): the worn alphas, each with a
//! switch, the worn HUDs, each with a button to take it off, the pieces
//! that go with the last one put on (`sets`), then the history
//! (`history`). With room for all of them they stand one under the other,
//! each under a header that counts what it holds and folds it, as the user
//! left it. A column too low to give each open section a useful height
//! (`slack`) shows them as tabs instead, one at a time with the whole
//! height; the rail of a narrow window opens the same tabs
//! (`columns::rail`). A header's last button opens its section large over
//! the look (`side_big`). A name too long for the column ends with "…" and
//! shows whole on hover.

use super::*;
use egui::{Align, Layout, UiBuilder};

/// The share of the column a list of alphas or of HUDs takes before it
/// scrolls, so that the history under them keeps its room.
const LIST_SHARE: f32 = 0.22;
/// A section's header row.
const HEADER: f32 = 26.0;
/// Between two sections.
pub(super) const APART: f32 = 6.0;
/// The picture of an alpha's or a HUD's row (`ROW` tall).
const PIC: f32 = 22.0;
/// The buttons under the HUDs, and under the pieces that go together.
pub(super) const BUTTON: f32 = 28.0;
/// The tabs' cells, inside their track.
const TAB: f32 = 26.0;
/// An empty section's line, when reckoning the column (`slack`).
const NOTE: f32 = 20.0;
/// The line that says whose pieces go together, the same way.
const SUBJECT: f32 = 16.0;
/// The least height of the history's rows worth showing: two moments, and
/// enough of a third to see that the list goes on.
const HISTORY_LEAST: f32 = 84.0;
/// The room the stacked panel must have to spare before the tabs give way
/// to it again: about a row, so that a window's edge moved to and fro, or a
/// HUD taken off, does not turn the panel over each time.
const SPARE: f32 = 36.0;

/// A section of the side panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Section {
    #[default]
    Alphas,
    Huds,
    GoesWith,
    History,
}

impl Section {
    /// In the order of the panel, of its tabs and of the rail.
    pub(super) const ALL: [Section; 4] = [Section::Alphas, Section::Huds, Section::GoesWith, Section::History];

    pub(super) fn icon(self) -> &'static str {
        match self {
            Section::Alphas => "Inv_Alpha",
            Section::Huds => "device-gamepad-2-filled",
            Section::GoesWith => "puzzle-filled",
            Section::History => "history",
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Section::Alphas => aurora_i18n::tr!("outfit-studio-alphas"),
            Section::Huds => aurora_i18n::tr!("outfit-studio-huds"),
            Section::GoesWith => aurora_i18n::tr!("outfit-studio-set-title"),
            Section::History => aurora_i18n::tr!("outfit-studio-history"),
        }
    }

    /// Where egui's memory keeps whether the section is folded.
    fn id(self) -> egui::Id {
        let key = match self {
            Section::Alphas => "alphas",
            Section::Huds => "huds",
            Section::GoesWith => "goes_with",
            Section::History => "history",
        };
        egui::Id::unique(("outfit_studio_side", key))
    }

    /// Open or folded, with the window's other states in egui's memory.
    fn fold(self, ctx: &egui::Context) -> egui::collapsing_header::CollapsingState {
        egui::collapsing_header::CollapsingState::load_with_default_open(ctx, self.id(), true)
    }
}

/// The side panel's form, for as long as the window lives (`State::side`).
#[derive(Default)]
pub(super) struct Panel {
    /// The section shown alone, as a tab or beside the rail.
    pub(super) tab: Section,
    /// The panel showed its tabs on the last frame (`tabbed`).
    tabs: bool,
    /// The section opened large over the look (`side_big`).
    pub(super) big: Option<Section>,
}

/// What each section holds, as the panel lists it: worn alphas, worn HUDs
/// (the viewer's own left out), the pieces that go together, the moments
/// of the history.
pub(super) fn counts(view: &View, st: &mut State) -> [usize; 4] {
    let pieces = sets::shown(view, st).map_or(0, |(_, groups)| groups.iter().map(|g| g.items.len()).sum());
    [view.alphas().len(), view.huds().len(), pieces, view.data.history.len()]
}

/// Forgets the alphas and HUDs the panel took off once they are worn again
/// or gone from the inventory.
pub(super) fn tidy(view: &View, st: &mut State) {
    let inv = view.inv();
    let (alphas, huds) = (view.alphas(), view.huds());
    st.alphas_off.retain(|id| !alphas.contains(id) && inv.items.contains_key(id));
    st.huds_off
        .retain(|(id, _)| !huds.iter().any(|(h, _)| h == id) && inv.items.contains_key(id));
}

/// What the stacked panel would hold, for the height it needs (`slack`).
struct Held {
    /// The sections open, in the order of `Section::ALL`.
    open: [bool; 4],
    alphas: usize,
    huds: usize,
    /// The buttons under the HUDs.
    buttons: usize,
    /// Pieces go with the last one put on: that section shows.
    pieces: bool,
}

impl Held {
    fn of(ctx: &egui::Context, view: &View, st: &mut State) -> Self {
        Self {
            open: Section::ALL.map(|section| section.fold(ctx).is_open()),
            alphas: view.alphas().len() + st.alphas_off.len(),
            huds: view.huds().len(),
            buttons: usize::from(!view.huds().is_empty()) + usize::from(!st.huds_off.is_empty()),
            pieces: sets::shown(view, st).is_some(),
        }
    }
}

/// The height a list of alphas or HUDs takes in a stacked panel `height`
/// tall before it scrolls.
fn list_cap(height: f32) -> f32 {
    (height * LIST_SHARE).max(2.0 * ROW + 4.0)
}

/// What a stacked panel `height` tall has to spare once each open section
/// has a useful height: a row of pictures (`picture` tall) for the pieces
/// that go together, `HISTORY_LEAST` for the history, which come after the
/// lists and get what these leave. Less than nothing: the panel is too low
/// for all of them. It follows what `panel` lays out, `gap` being egui's
/// room between two rows.
fn slack(height: f32, gap: f32, picture: f32, held: &Held) -> f32 {
    let list = |rows: usize| match rows {
        0 => NOTE,
        rows => (rows as f32 * (ROW + gap) - gap).min(list_cap(height)),
    };
    let [alphas, huds, pieces, history] = held.open;
    let mut left = height - HEADER - gap;
    if alphas {
        left -= list(held.alphas) + gap;
    }
    left -= APART + HEADER + gap;
    if huds {
        left -= list(held.huds) + gap + held.buttons as f32 * (BUTTON + gap);
    }
    let mut spare = f32::INFINITY;
    if held.pieces {
        left -= APART + HEADER + gap;
        if pieces {
            left -= SUBJECT + gap;
            let pictures = left * sets::SHARE;
            spare = pictures - picture;
            left -= pictures + gap + BUTTON + gap;
        }
    }
    left -= APART + HEADER + gap;
    spare.min(if history { left - HISTORY_LEAST } else { left })
}

/// Whether the panel shows tabs, `slack` being what the stacked one would
/// have to spare and `tabs` its form until now: the tabs come as soon as it
/// is too low, and stay until there is some room to spare again.
fn wants_tabs(tabs: bool, slack: f32) -> bool {
    slack < if tabs { SPARE } else { 0.0 }
}

/// The panel in its column: its sections one under the other, or as tabs
/// when the column is too low for them.
pub(super) fn panel(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    tidy(view, st);
    let height = ui.available_height();
    let held = Held::of(ui.ctx(), view, st);
    let picture = sets::picture(ui.available_width());
    st.side.tabs = wants_tabs(st.side.tabs, slack(height, ui.spacing().item_spacing.y, picture, &held));
    if st.side.tabs {
        tabbed(ui, p, view, st, out);
        return;
    }
    // a list of alphas or HUDs scrolls past its share of the column, so
    // that the history under them keeps its room
    let cap = list_cap(height);
    alphas(ui, p, view, st, out, cap);
    huds(ui, p, view, st, out, cap);
    sets::section(ui, p, view, st, out);
    history::section(ui, p, view, st, out);
}

/// The sections as tabs: their icons and counts in one track, the chosen
/// one's name with its buttons under it, then that section alone with the
/// height left. Also what the rail opens.
pub(super) fn tabbed(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    tidy(view, st);
    let counts = counts(view, st);
    let width = ui.available_width();
    if let Some(section) = tab_row(ui, p, "outfit_studio_side_tabs", width, st.side.tab, counts) {
        st.side.tab = section;
    }
    let section = st.side.tab;
    let (row, _) = ui.allocate_exact_size(Vec2::new(width, HEADER), Sense::hover());
    let end = buttons(ui, p, st, section, row, &mut |ui, st| {
        if section == Section::History {
            history::clear_button(ui, p, view, st, out);
        }
    });
    let left = row.left() + 6.0;
    let font = widgets::control_font(ui, 13.0);
    let room = (end - 6.0 - left).max(0.0);
    widgets::paint_elided(ui, section.title(), pos2(left, row.center().y), room, font, p.ink);
    if is_large(ui, p, st, section) {
        return;
    }
    let height = ui.available_height();
    match section {
        Section::Alphas => alpha_rows(ui, p, view, st, out, height),
        Section::Huds => {
            // the list leaves the buttons under it their room
            let gap = ui.spacing().item_spacing.y;
            let under = usize::from(!view.huds().is_empty()) + usize::from(!st.huds_off.is_empty());
            let cap = height - under as f32 * (BUTTON + gap) - gap;
            hud_rows(ui, p, view, st, out, cap.max(2.0 * ROW));
        }
        Section::GoesWith => sets::alone(ui, p, view, st, out),
        Section::History => history::rows(ui, p, view, st, out, false),
    }
}

/// The sections' tabs in a track `width` wide: each its icon and how many
/// it holds (nothing for an empty one), its name on hover. The section
/// clicked, when it was not the chosen one.
pub(super) fn tab_row(ui: &mut egui::Ui, p: &Palette, id: &str, width: f32, chosen: Section, counts: [usize; 4]) -> Option<Section> {
    let numbers = counts.map(|n| if n == 0 { String::new() } else { n.to_string() });
    let cells: Vec<(widgets::TrackFace, &str, &str)> = Section::ALL
        .iter()
        .zip(&numbers)
        .map(|(section, number)| (widgets::TrackFace::Icon(section.icon()), number.as_str(), section.title()))
        .collect();
    let across = (width - 2.0 * widgets::TRACK_INSET) / cells.len() as f32;
    let at = Section::ALL.iter().position(|section| *section == chosen).unwrap_or(0);
    widgets::icon_track_inline(ui, p, id, Vec2::new(across, TAB), at, widgets::TrackLit::Quiet, &cells)
        .and_then(|picked| Section::ALL.get(picked).copied())
}

/// The buttons at the right end of a section's head line `row`: the one
/// that opens it large, then what the section adds before it (`more`: the
/// history's Clear). Returns the left edge of the last one.
fn buttons(
    ui: &mut egui::Ui,
    p: &Palette,
    st: &mut State,
    section: Section,
    row: Rect,
    more: &mut dyn FnMut(&mut egui::Ui, &mut State),
) -> f32 {
    let mut right = ui.new_child(
        UiBuilder::new()
            .id_salt(("outfit_studio_side_buttons", section))
            .max_rect(row)
            .layout(Layout::right_to_left(Align::Center)),
    );
    right.spacing_mut().item_spacing.x = 4.0;
    let on = st.side.big == Some(section);
    let (icon, tip) = if on {
        ("arrows-minimize", aurora_i18n::tr!("outfit-studio-side-smaller"))
    } else {
        ("arrows-maximize", aurora_i18n::tr!("outfit-studio-side-larger"))
    };
    if widgets::icon_toggle(&mut right, p, icon, tip, on) {
        st.side.big = if on { None } else { Some(section) };
    }
    more(&mut right, st);
    right.min_rect().left()
}

/// Whether `section` is open large over the look: then a line says so
/// here, instead of the same rows twice.
pub(super) fn is_large(ui: &mut egui::Ui, p: &Palette, st: &State, section: Section) -> bool {
    let large = st.side.big == Some(section);
    if large {
        note(ui, p, aurora_i18n::tr!("outfit-studio-side-is-large"));
    }
    large
}

/// The worn alpha layers, then those the panel took off, each with its
/// switch; at most `cap` tall before the list scrolls.
fn alphas(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, cap: f32) {
    let section = Section::Alphas;
    if header(ui, p, st, section, view.alphas().len(), &mut |_, _| {}) && !is_large(ui, p, st, section) {
        alpha_rows(ui, p, view, st, out, cap);
    }
}

/// The alphas as listed: the worn ones, on, then those switched off here.
pub(super) fn alpha_list(view: &View, st: &State) -> Vec<(Uuid, bool)> {
    let worn = view.alphas().iter().map(|id| (*id, true));
    worn.chain(st.alphas_off.iter().map(|id| (*id, false))).collect()
}

fn alpha_rows(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, cap: f32) {
    let rows = alpha_list(view, st);
    if rows.is_empty() {
        note(ui, p, aurora_i18n::tr!("outfit-studio-no-alphas"));
        return;
    }
    let mut flipped = None;
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_alphas")
        .max_height(cap)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            for (id, on) in &rows {
                if alpha_row(ui, p, view, st, *id, *on) {
                    flipped = Some((*id, *on));
                }
            }
        });
    if let Some((id, on)) = flipped {
        flip(st, out, id, on);
    }
}

/// An alpha's switch flipped: a worn one (`on`) comes off and stays listed,
/// one taken off here goes back on beside the others.
pub(super) fn flip(st: &mut State, out: &mut Out, id: Uuid, on: bool) {
    if on {
        st.alphas_off.push(id);
        out.requests.push(Request::Plain(Action::RemoveItems(vec![id])));
    } else {
        st.alphas_off.retain(|a| *a != id);
        out.requests.push(Request::Plain(Action::WearItems {
            items: vec![id],
            replace: false,
            point: 0,
        }));
    }
}

/// The worn HUDs, each with a button to take it off, at most `cap` tall
/// before the list scrolls; all of them at once, and back on.
fn huds(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, cap: f32) {
    ui.add_space(APART);
    let section = Section::Huds;
    if header(ui, p, st, section, view.huds().len(), &mut |_, _| {}) && !is_large(ui, p, st, section) {
        hud_rows(ui, p, view, st, out, cap);
    }
}

fn hud_rows(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, cap: f32) {
    let width = ui.available_width();
    if view.huds().is_empty() {
        note(ui, p, aurora_i18n::tr!("outfit-studio-no-huds"));
    } else {
        let mut detach = None;
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("outfit_studio_huds")
            .max_height(cap)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for (id, point) in view.huds() {
                    if hud_row(ui, p, view, st, *id, *point) {
                        detach = Some((*id, *point));
                    }
                }
            });
        if let Some((id, point)) = detach {
            take_off(st, out, id, point);
        }
        ui.add_space(2.0);
        detach_all(ui, p, view, st, out, width);
    }
    put_back(ui, p, view, st, out, width);
}

/// Takes one HUD off, kept with its point to go back on (`put_back`).
pub(super) fn take_off(st: &mut State, out: &mut Out, id: Uuid, point: u8) {
    st.huds_off.push((id, point));
    out.requests.push(Request::Plain(Action::RemoveItems(vec![id])));
}

/// "Detach all HUDs", `width` wide (its words' own width for 0).
pub(super) fn detach_all(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, width: f32) {
    let huds = view.huds();
    if widgets::action_button_if(
        ui,
        p,
        "player-eject-filled",
        aurora_i18n::tr!("outfit-studio-detach-all-huds"),
        widgets::ActionKind::Flat,
        Vec2::new(width, BUTTON),
        !view.busy,
    )
    .on_hover_text(aurora_i18n::tr!("outfit-studio-detach-all-huds-tip"))
    .clicked()
    {
        st.huds_off.extend(huds.iter().copied());
        out.requests
            .push(Request::Plain(Action::RemoveItems(huds.iter().map(|(id, _)| *id).collect())));
    }
}

/// "Put the HUDs back on", `width` wide as `detach_all`; nothing while the
/// panel took none off.
pub(super) fn put_back(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, width: f32) {
    if st.huds_off.is_empty() {
        return;
    }
    if widgets::action_button_if(
        ui,
        p,
        "arrow-back-up",
        aurora_i18n::tr!("outfit-studio-reattach-huds"),
        widgets::ActionKind::Flat,
        Vec2::new(width, BUTTON),
        !view.busy,
    )
    .on_hover_text(aurora_i18n::tr!("outfit-studio-reattach-huds-tip"))
    .clicked()
    {
        let wear = st
            .huds_off
            .drain(..)
            .map(|(item, point)| appearance::WearRequest {
                item,
                replace: false,
                point,
            })
            .collect();
        out.requests.push(Request::Plain(Action::Force { remove: Vec::new(), wear }));
    }
}

/// A section's header in the stacked panel: its icon, its title and how
/// many it holds, which fold the section, the caret after them saying which
/// way; at its right end the button that opens it large, and before that
/// one what the section adds (`more`). A section opened here is the one the
/// tabs show if the column gets too low for it. Returns whether it is open.
pub(super) fn header(
    ui: &mut egui::Ui,
    p: &Palette,
    st: &mut State,
    section: Section,
    count: usize,
    more: &mut dyn FnMut(&mut egui::Ui, &mut State),
) -> bool {
    let title = section.title();
    let mut state = section.fold(ui.ctx());
    let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), HEADER), Sense::hover());
    let end = buttons(ui, p, st, section, row, more);
    // what folds stops before the buttons: a click on one is theirs alone
    let rect = Rect::from_min_max(row.min, pos2((end - 4.0).max(row.left()), row.bottom()));
    let resp = ui.interact(rect, section.id().with("fold"), Sense::click());
    if resp.clicked() {
        state.toggle(ui);
        state.store(ui.ctx());
        if state.is_open() {
            st.side.tab = section;
        }
    }
    let open = state.is_open();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, ui.is_enabled(), title));
    if ui.is_rect_visible(rect) {
        let hot = resp.hovered() || resp.has_focus();
        let painter = ui.painter();
        if hot {
            painter.rect_filled(rect, ui.visuals().window_corner_radius, p.raised);
        }
        let middle = rect.center().y;
        widgets::paint_glyph(painter, section.icon(), pos2(rect.left() + 12.0, middle), 17.0, p.violet_light);
        let font = widgets::control_font(ui, 13.0);
        let caret = rect.right() - 10.0;
        let left = rect.left() + 28.0;
        // no count on an empty section, like the places of the look
        let counted = (count > 0).then(|| painter.layout_no_wrap(format!(" · {count}"), font.clone(), p.muted));
        let counted_width = counted.as_ref().map_or(0.0, |g| g.size().x);
        let named = widgets::elided_galley(
            ui,
            RichText::new(title).font(font).color(p.ink),
            (caret - 12.0 - left - counted_width).max(0.0),
        );
        let after = left + named.size().x;
        widgets::paint_row_text(painter, named, left, middle, p.ink);
        if let Some(counted) = counted {
            widgets::paint_row_text(painter, counted, after, middle, p.muted);
        }
        let caret_color = if hot { p.ink } else { p.muted };
        widgets::paint_glyph(painter, widgets::disclosure_caret(open), pos2(caret, middle), 12.0, caret_color);
    }
    open
}

/// What an empty section says, under its title and in line with it (the
/// header's text starts 28 points in), wrapped to the column rather than
/// cut.
pub(super) fn note(ui: &mut egui::Ui, p: &Palette, text: &str) {
    egui::Frame::NONE
        .inner_margin(egui::Margin {
            left: 28,
            right: 4,
            top: 0,
            bottom: 4,
        })
        .show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).size(11.5).color(p.muted)).wrap());
        });
}

/// An alpha's row: its picture, its name (dimmed while off), its switch.
/// True when the switch flipped.
fn alpha_row(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, id: Uuid, on: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::hover());
    let control = Rect::from_center_size(
        pos2(rect.right() - 2.0 - widgets::SWITCH_SIZE.x / 2.0, rect.center().y),
        widgets::SWITCH_SIZE,
    );
    let name = view.name(id);
    let cut = row_face(ui, p, view, st, rect, control.left(), id, &name, !on);
    let flipped = alpha_switch(ui, p, view, control, id, on);
    // the switch has its own say: the whole name on the rest of the row
    if cut && resp.hover_pos().is_some_and(|at| at.x < control.left()) {
        resp.on_hover_text(name);
    }
    flipped
}

/// An alpha's switch in `rect`, greyed while a change is on its way. True
/// when it flipped.
pub(super) fn alpha_switch(ui: &mut egui::Ui, p: &Palette, view: &View, rect: Rect, id: Uuid, on: bool) -> bool {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect).id_salt(("outfit_studio_alpha", id)));
    let mut state = on;
    child
        .add_enabled_ui(!view.busy, |ui| widgets::switch(ui, p, &mut state).changed())
        .inner
}

/// A HUD's row: its picture, its name, the button that takes it off; the
/// whole name and the point it is worn on show on hover. True when the
/// button was clicked.
fn hud_row(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, id: Uuid, point: u8) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::hover());
    let control = Rect::from_center_size(pos2(rect.right() - 12.0, rect.center().y), Vec2::splat(20.0));
    let name = view.name(id);
    row_face(ui, p, view, st, rect, control.left(), id, &name, false);
    let mut child = ui.new_child(UiBuilder::new().max_rect(control).id_salt(("outfit_studio_hud", id)));
    let detach = widgets::icon_button(
        &mut child,
        p,
        "player-eject-filled",
        aurora_i18n::tr!("outfit-studio-detach-hud"),
        !view.busy,
    );
    if resp.hover_pos().is_some_and(|at| at.x < control.left()) {
        let at = point_label(view.world, point);
        resp.on_hover_text(if at.is_empty() { name } else { format!("{name}\n{at}") });
    }
    detach
}

/// What an alpha's and a HUD's rows share: the picture, then the name up
/// to `end`, cut with "…". True when the name was cut.
fn row_face(ui: &egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, end: f32, id: Uuid, name: &str, dim: bool) -> bool {
    let pic = Rect::from_min_size(pos2(rect.left() + 2.0, rect.center().y - PIC / 2.0), Vec2::splat(PIC));
    thumb(ui, p, view, st, pic, id, dim);
    let left = pic.right() + 8.0;
    let color = if dim { p.muted } else { p.ink };
    widgets::paint_elided(
        ui,
        name,
        pos2(left, rect.center().y),
        (end - 8.0 - left).max(0.0),
        egui::FontId::proportional(12.0),
        color,
    )
}

/// A row's small picture: the item's own (`item_picture`), else the
/// inventory's icon of its kind on a sunken face; veiled while `dim` (an
/// alpha switched off).
fn thumb(ui: &egui::Ui, p: &Palette, view: &View, st: &mut State, rect: Rect, id: Uuid, dim: bool) {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    match item_picture(st, view, id) {
        Some(t) => {
            paint_cover(ui, rect, t);
            extra_icons::corner(ui, p, view, id, rect, false);
        }
        None => {
            ui.painter().rect_filled(rect, radius, p.field);
            let (glyph, color) = view.glyph(id, p);
            paint_glyph(ui, glyph, rect.shrink(rect.width() * 0.2), color);
        }
    }
    if dim {
        ui.painter().rect_filled(rect, radius, p.panel.gamma_multiply(0.6));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// egui's room between two rows, and a picture of the pieces in the
    /// least side panel.
    const GAP: f32 = 6.0;
    const PICTURE: f32 = 66.0;
    /// About the column's height as the window opens on a usual screen
    /// (1170 × 700) and maximised on a full HD one.
    const OPENS: f32 = 566.0;
    const MAXIMISED: f32 = 866.0;

    fn held(alphas: usize, huds: usize, pieces: bool) -> Held {
        Held {
            open: [true; 4],
            alphas,
            huds,
            buttons: usize::from(huds > 0),
            pieces,
        }
    }

    /// The tabs show, or not, in a column of this height just opened.
    fn tabs_at(height: f32, held: &Held) -> bool {
        wants_tabs(false, slack(height, GAP, PICTURE, held))
    }

    #[test]
    fn a_column_with_room_stacks_its_sections_and_a_low_one_shows_tabs() {
        // a usual outfit: a few alphas and HUDs, a piece just put on
        assert!(!tabs_at(MAXIMISED, &held(3, 3, true)));
        assert!(tabs_at(OPENS, &held(3, 3, true)));
        // many of them scroll in their share and still fit a tall column
        assert!(!tabs_at(MAXIMISED, &held(12, 12, true)));
        assert!(tabs_at(OPENS, &held(12, 12, true)));
        // little to show, or nothing that goes together: room enough
        assert!(!tabs_at(OPENS, &held(1, 1, false)));
        assert!(!tabs_at(OPENS, &held(12, 12, false)));
        assert!(tabs_at(300.0, &held(12, 12, false)));
    }

    #[test]
    fn a_folded_section_asks_only_for_its_header() {
        let mut held = held(12, 12, true);
        assert!(tabs_at(OPENS, &held));
        held.open = [false, false, true, true];
        assert!(!tabs_at(OPENS, &held));
        // opened again, it asks for its rows
        held.open = [true, true, true, true];
        assert!(tabs_at(OPENS, &held));
        held.open = [false; 4];
        assert!(!tabs_at(200.0, &held), "four headers fit about anywhere");
    }

    #[test]
    fn the_stacked_panel_leaves_the_history_its_least_height() {
        // the history's rows are what is left once the others took theirs
        let held = held(12, 12, false);
        for step in 0..120u16 {
            let height = 300.0 + f32::from(step) * 5.0;
            let list = (12.0 * (ROW + GAP) - GAP).min(list_cap(height));
            let headers = 3.0 * (HEADER + GAP) + 2.0 * APART;
            let rows = height - headers - 2.0 * (list + GAP) - BUTTON - GAP;
            assert!(
                (slack(height, GAP, PICTURE, &held) - (rows - HISTORY_LEAST)).abs() < 0.01,
                "{height}"
            );
            if !tabs_at(height, &held) {
                assert!(rows >= HISTORY_LEAST, "{height}: {rows}");
            }
        }
    }

    #[test]
    fn a_taller_column_never_has_less_to_spare() {
        for held in [held(0, 0, false), held(3, 3, true), held(12, 12, true)] {
            let mut last = f32::NEG_INFINITY;
            for height in 100u16..1400 {
                let spare = slack(f32::from(height), GAP, PICTURE, &held);
                assert!(spare >= last - 0.01, "{height}: {spare} after {last}");
                last = spare;
            }
        }
    }

    #[test]
    fn resizing_turns_the_panel_over_once_each_way() {
        let held = held(3, 3, true);
        let mut tabs = false;
        let mut turns = Vec::new();
        // the window's edge up, then down again, a point at a time
        for height in (200u16..=1000).rev().chain(200..=1000) {
            let wants = wants_tabs(tabs, slack(f32::from(height), GAP, PICTURE, &held));
            if wants != tabs {
                turns.push(height);
                tabs = wants;
            }
        }
        assert_eq!(turns.len(), 2, "{turns:?}");
        assert!(turns[1] >= turns[0] + 24, "a hand's tremble must not turn it back: {turns:?}");
        assert!(!tabs);
    }

    #[test]
    fn the_tabs_hold_a_count_beside_their_icon_in_the_least_panel() {
        let cell = (SIDE_WIDTH - 2.0 * widgets::TRACK_INSET) / Section::ALL.len() as f32;
        // the icon, the room after it and two digits, clear of the cell's ends
        assert!(cell >= 16.0 + 6.0 + 2.0 * 7.5 + 8.0, "{cell}");
    }
}
