//! The Outfit Studio's top bar and the wardrobe's tabs. The bar holds
//! Undo, Redo, Shuffle and the "Always add" switch on the left, the name to
//! save the look under joined to its "Save as an outfit" button in the
//! middle, and on the right the photos still to take of the worn pieces, the
//! camera's three views, the tools, the Studio's settings and the help. Every width
//! comes from the bar's own width (`fit_width`, `place`): the name field
//! takes the room the sides leave, up to `FIELD_MAX`; on a narrow window
//! the newest pieces give way first (the photos button keeps its count
//! alone, then "Always add" its icon), then the views' names go, then the
//! field shrinks, then Undo and Save keep only their icons, so that nothing
//! wraps or runs off the window at its least size. Aurora's own, like the
//! window.

use super::*;

/// The bar's height: Undo, Redo and Shuffle, and the tracks around the save
/// group and the views.
const HEIGHT: f32 = 30.0;
/// A control inside a track (`widgets::wide_button_track`).
const CELL: f32 = HEIGHT - 2.0 * widgets::TRACK_INSET;
/// Between the cells of a track, as `widgets::button_track` spaces them.
const CELL_GAP: f32 = 2.0;
/// Between two pieces of one side.
const GAP: f32 = 8.0;
/// The least room between a side and the save group.
const SIDE_GAP: f32 = 16.0;
/// The name field is never wider: on a maximised window a longer field
/// only leaves a long empty strip.
const FIELD_MAX: f32 = 360.0;
/// Under this, the photos button keeps its count alone, then "Always add"
/// its icon, then the views their icons.
const FIELD_ROOMY: f32 = 190.0;
/// Under this, Undo and then Save show their icons alone.
const FIELD_MIN: f32 = 120.0;
/// Below the window's least size the field still shows a few letters.
const FIELD_LEAST: f32 = 48.0;
/// Undo with its label is never narrower, so that it reads as Shuffle's pair.
const UNDO_LEAST: f32 = 96.0;
/// What `shuffle::button` takes with a short label (its space before it and
/// its face): only a guess for `fit_width`, the room it leaves is measured
/// once it is drawn.
const SHUFFLE_GUESS: f32 = 114.0;
/// A view's icon, the gap before its name, the room on each side, its font.
const VIEW_ICON: f32 = 15.0;
const VIEW_ICON_GAP: f32 = 6.0;
const VIEW_PAD: f32 = 9.0;
const VIEW_FONT: f32 = 12.0;
/// The tabs' width over the categories before the wardrobe column was ever
/// measured (the demo can open on the categories): about that column's.
const TABS_GUESS: f32 = 360.0;
/// "Always add" (`Edit::AlwaysAdd`): two shapes laid over each other, what
/// is dropped joining what is worn.
const ALWAYS_ICON: &str = "layers-intersect";
/// The photos still to take of the worn pieces (`photos`).
const PHOTO_ICON: &str = "camera-filled";
/// The Studio's settings (`settings`), the icon the viewer's Preferences
/// have on the toolbar.
const SETTINGS_ICON: &str = "settings-filled";

/// The camera's views, with the icons the camera controls give them
/// (`ui::controls`: front `user-circle`, side `user-square`, rear `user`).
fn views_list() -> [(CameraView, &'static str, &'static str); 3] {
    [
        (CameraView::Front, "user-circle", aurora_i18n::tr!("outfit-studio-camera-front")),
        (CameraView::Side, "user-square", aurora_i18n::tr!("outfit-studio-camera-side")),
        (CameraView::Back, "user", aurora_i18n::tr!("outfit-studio-camera-back")),
    ]
}

/// The widths of the bar's pieces with their labels, in this frame's fonts.
#[derive(Clone, Copy, Debug)]
struct Measures {
    undo: f32,
    /// Redo, beside Undo: an icon alone.
    redo: f32,
    shuffle: f32,
    save: f32,
    /// One view with its name: the widest name sets all three.
    view: f32,
    help: f32,
    /// "Always add" with its name.
    always: f32,
    /// The photos button with its words, and with its count alone; none
    /// while every worn piece that can be photographed has a picture.
    photos: Option<(f32, f32)>,
    /// The settings' gear: an icon alone.
    gear: f32,
    /// The tools (`tools`): an icon alone.
    tools: f32,
}

/// Which pieces keep their labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fit {
    undo_label: bool,
    save_label: bool,
    view_labels: bool,
    /// "Always add" keeps its name beside its icon.
    always_label: bool,
    /// The photos button says in words how many pieces have no picture;
    /// else it shows their count alone.
    photos_label: bool,
}

impl Measures {
    /// `photos`: the worn pieces without a picture (`photos::missing`).
    fn of(ui: &egui::Ui, photos: usize) -> Self {
        let name = |text: &str| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), egui::FontId::proportional(VIEW_FONT), egui::Color32::PLACEHOLDER)
                .size()
                .x
        };
        let widest = views_list().iter().map(|&(_, _, label)| name(label)).fold(0.0, f32::max);
        Self {
            undo: widgets::action_button_fit(ui, "arrow-back-up", aurora_i18n::tr!("outfit-studio-undo")).max(UNDO_LEAST),
            redo: HEIGHT,
            shuffle: SHUFFLE_GUESS.max(4.0 + widgets::action_button_fit(ui, "arrows-shuffle", aurora_i18n::tr!("outfit-studio-shuffle"))),
            save: widgets::action_button_fit(ui, "device-floppy-filled", aurora_i18n::tr!("outfit-studio-save")),
            view: 2.0 * VIEW_PAD + VIEW_ICON + VIEW_ICON_GAP + widest,
            help: HEIGHT,
            always: widgets::action_button_fit(ui, ALWAYS_ICON, aurora_i18n::tr!("outfit-studio-always-add-short")),
            photos: (photos > 0).then(|| {
                let words = aurora_i18n::tr!("outfit-studio-photos-missing", count = photos);
                (
                    widgets::action_button_fit(ui, PHOTO_ICON, &words),
                    widgets::action_button_fit(ui, PHOTO_ICON, &photos.to_string()),
                )
            }),
            gear: HEIGHT,
            tools: HEIGHT,
        }
    }

    fn undo(&self, fit: Fit) -> f32 {
        if fit.undo_label { self.undo } else { HEIGHT }
    }

    fn save_button(&self, fit: Fit) -> f32 {
        if fit.save_label { self.save } else { CELL }
    }

    fn view(&self, fit: Fit) -> f32 {
        if fit.view_labels { self.view } else { CELL }
    }

    fn always(&self, fit: Fit) -> f32 {
        if fit.always_label { self.always } else { HEIGHT }
    }

    /// The photos button and the gap before it: nothing while it does not
    /// show.
    fn photos(&self, fit: Fit) -> f32 {
        match self.photos {
            Some((words, count)) => GAP + if fit.photos_label { words } else { count },
            None => 0.0,
        }
    }

    /// The track of the three views.
    fn views(&self, fit: Fit) -> f32 {
        track(3, self.view(fit))
    }

    /// Where the left side ends, from the bar's left edge.
    fn left(&self, fit: Fit) -> f32 {
        self.undo(fit) + GAP + self.redo + GAP + self.shuffle + GAP + self.always(fit)
    }

    /// What the right side takes, from the bar's right edge.
    fn right(&self, fit: Fit) -> f32 {
        self.help + GAP + self.gear + GAP + self.tools + GAP + self.views(fit) + self.photos(fit)
    }

    /// The room the name field has in a bar `width` wide.
    fn room(&self, width: f32, fit: Fit) -> f32 {
        width - self.left(fit) - self.right(fit) - 2.0 * SIDE_GAP - chrome(self.save_button(fit))
    }
}

/// A track holding `count` cells `cell` wide.
fn track(count: usize, cell: f32) -> f32 {
    let n = count as f32;
    n * cell + (n - 1.0).max(0.0) * CELL_GAP + 2.0 * widgets::TRACK_INSET
}

/// What the save group takes beside its field: the track's insets, the gap
/// and the button.
fn chrome(save_button: f32) -> f32 {
    2.0 * widgets::TRACK_INSET + CELL_GAP + save_button
}

/// How the bar fits `width`: every piece with its label while the field
/// keeps a roomy width; then the photos button keeps its count alone and
/// "Always add" its icon, the bar's newest pieces; then the views' names go
/// (their help tags still name them); then the field shrinks down to
/// `FIELD_MIN`; then Undo, and last Save, keep only their icons.
fn fit_width(width: f32, m: &Measures) -> Fit {
    let mut fit = Fit {
        undo_label: true,
        save_label: true,
        view_labels: true,
        always_label: true,
        photos_label: true,
    };
    if m.room(width, fit) < FIELD_ROOMY {
        fit.photos_label = false;
    }
    if m.room(width, fit) < FIELD_ROOMY {
        fit.always_label = false;
    }
    if m.room(width, fit) < FIELD_ROOMY {
        fit.view_labels = false;
    }
    if m.room(width, fit) < FIELD_MIN {
        fit.undo_label = false;
    }
    if m.room(width, fit) < FIELD_MIN {
        fit.save_label = false;
    }
    fit
}

/// The name field's width and the save group's left edge, once both sides
/// are drawn: `from` is where the left side ends, `to` where the right side
/// starts. The field takes the room between them up to `FIELD_MAX`, and the
/// group sits in the middle of the bar (`left`..`right`) as far as it stays
/// `SIDE_GAP` away from both sides.
fn place(left: f32, right: f32, from: f32, to: f32, save_button: f32) -> (f32, f32) {
    let chrome = chrome(save_button);
    let field = (to - from - 2.0 * SIDE_GAP - chrome).clamp(FIELD_LEAST, FIELD_MAX);
    let group = field + chrome;
    let least = from + SIDE_GAP;
    let most = (to - SIDE_GAP - group).max(least);
    (field, ((left + right - group) / 2.0).clamp(least, most))
}

/// A part of the bar, laid out on its own.
fn region(ui: &mut egui::Ui, rect: Rect, salt: &str, layout: egui::Layout) -> egui::Ui {
    let mut region = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("outfit_studio_top_bar", salt))
            .max_rect(rect)
            .layout(layout),
    );
    region.spacing_mut().item_spacing.x = GAP;
    region
}

/// The bar over the wardrobe, the look and the side panel. The sides are
/// drawn first, so that the save group takes exactly the room they leave,
/// whatever Shuffle and the help take.
pub(super) fn show(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let room = ui.available_rect_before_wrap();
    let bar = Rect::from_min_size(room.min, Vec2::new(room.width(), HEIGHT));
    let missing = super::photos::missing(view);
    let measures = Measures::of(ui, missing);
    let fit = fit_width(bar.width(), &measures);
    let mut left = region(ui, bar, "left", egui::Layout::left_to_right(egui::Align::Center));
    let steps = history::here(view, st);
    undo(&mut left, p, view, &steps, out, &measures, fit);
    redo(&mut left, p, view, &steps, out, &measures);
    shuffle::button(&mut left, p, view, st, out);
    always_add(&mut left, p, view, out, &measures, fit);
    let mut right = region(ui, bar, "right", egui::Layout::right_to_left(egui::Align::Center));
    intro::help_button(&mut right, p, view.data, st, out);
    gear(&mut right, p, view, st, out);
    tools::button(&mut right, p, out, Vec2::splat(measures.tools));
    views(&mut right, p, out, &measures, fit);
    photos(&mut right, p, view, out, missing, &measures, fit);
    let button = measures.save_button(fit);
    let (field, at) = place(bar.left(), bar.right(), left.min_rect().right(), right.min_rect().left(), button);
    let group = Rect::from_min_size(pos2(at, bar.top()), Vec2::new(field + chrome(button), HEIGHT));
    let mut middle = region(ui, group, "save", egui::Layout::left_to_right(egui::Align::Center));
    save(&mut middle, p, view, st, out, field, button, fit.save_label);
    ui.advance_cursor_after_rect(bar);
    ui.add_space(4.0);
}

/// "Always add" (`Edit::AlwaysAdd`, kept in the Studio's data): while it
/// is on, a piece dropped on the look is added to what is worn instead of
/// replacing it. Lit in the accent's wash while on, so that the mode stays
/// in sight; its icon alone on a narrow bar. Its help tag gives its whole
/// name and what it does.
fn always_add(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, m: &Measures, fit: Fit) {
    let on = view.data.view.always_add;
    let kind = if on {
        widgets::ActionKind::SoftAccent
    } else {
        widgets::ActionKind::Flat
    };
    let label = aurora_i18n::tr!("outfit-studio-always-add-short");
    let resp = widgets::action_button(
        ui,
        p,
        ALWAYS_ICON,
        if fit.always_label { label } else { "" },
        kind,
        Vec2::new(m.always(fit), HEIGHT),
    );
    let resp = widgets::help_tag(
        resp,
        p,
        aurora_i18n::tr!("outfit-studio-always-add"),
        aurora_i18n::tr!("outfit-studio-always-add-tip"),
    );
    if resp.clicked() {
        out.edits.push(Edit::AlwaysAdd(!on));
    }
}

/// The gear of the Studio's settings: its menu (`settings::menu`) holds the
/// choices of the features that have one, and stays open while they are
/// changed; the gear is lit while it is open, as a pressed key.
fn gear(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out) {
    let key = egui::Id::unique("outfit_studio_settings_open");
    let was_open = ui.ctx().data(|d| d.get_temp::<bool>(key)).unwrap_or(false);
    let kind = if was_open {
        widgets::ActionKind::SoftAccent
    } else {
        widgets::ActionKind::Flat
    };
    let resp = widgets::action_button(ui, p, SETTINGS_ICON, "", kind, Vec2::splat(HEIGHT))
        .on_hover_text(aurora_i18n::tr!("outfit-studio-settings"));
    // under the gear, flush with the bar's right end
    let open = menu::dropdown_placed(
        &resp,
        p,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        Some((egui::RectAlign::BOTTOM_END, 4.0)),
        |ui| settings::menu(ui, p, view, st, out),
    );
    if open != was_open {
        ui.ctx().data_mut(|d| d.insert_temp(key, open));
    }
}

/// The worn pieces that can be photographed and have no picture of their
/// own (`photos::missing`, here `missing`): one button takes them all in a
/// single photo mode, one after the other (`photos::start`). Shown only
/// while there are some, with their count in words, or the count alone on
/// a narrow bar; greyed while a picture is being taken.
fn photos(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, missing: usize, m: &Measures, fit: Fit) {
    let Some((words_width, count_width)) = m.photos else {
        return;
    };
    let words = aurora_i18n::tr!("outfit-studio-photos-missing", count = missing);
    let count = missing.to_string();
    let (text, width) = if fit.photos_label {
        (words.as_str(), words_width)
    } else {
        (count.as_str(), count_width)
    };
    let free = !view.pics.photo_busy;
    let resp = widgets::action_button_if(ui, p, PHOTO_ICON, text, widgets::ActionKind::Flat, Vec2::new(width, HEIGHT), free);
    let resp = widgets::help_tag(resp, p, &words, aurora_i18n::tr!("outfit-studio-photos-missing-tip"));
    if resp.clicked() && free {
        super::photos::start(view, out);
    }
}

/// Undo: one step back in the history from where the user is (`steps`), its
/// tooltip saying to what; the icon alone on a narrow bar, named by its help
/// tag.
fn undo(ui: &mut egui::Ui, p: &Palette, view: &View, steps: &history::Here, out: &mut Out, m: &Measures, fit: Fit) {
    let label = aurora_i18n::tr!("outfit-studio-undo");
    let undo = widgets::action_button_if(
        ui,
        p,
        "arrow-back-up",
        if fit.undo_label { label } else { "" },
        widgets::ActionKind::Flat,
        Vec2::new(m.undo(fit), HEIGHT),
        steps.undo.is_some() && !view.changing,
    );
    let to = history::undo_text(view, steps).map(|to| keys::tip(ui.ctx(), &to, keys::Command::Undo));
    let undo = match (fit.undo_label, to) {
        (true, Some(to)) => undo.on_hover_text(to),
        (true, None) => undo,
        (false, to) => widgets::help_tag(undo, p, label, to.as_deref().unwrap_or_default()),
    };
    if let Some(step) = steps.undo.filter(|_| undo.clicked() && !view.changing) {
        back_to(view, out, step);
    }
}

/// Redo: one step forward again, to a moment Undo or a click on a row of the
/// history came back from. Its icon alone, named by its help tag.
fn redo(ui: &mut egui::Ui, p: &Palette, view: &View, steps: &history::Here, out: &mut Out, m: &Measures) {
    let redo = widgets::action_button_if(
        ui,
        p,
        "arrow-forward-up",
        "",
        widgets::ActionKind::Flat,
        Vec2::new(m.redo, HEIGHT),
        steps.redo.is_some() && !view.changing,
    );
    let to = history::redo_text(view, steps).map(|to| keys::tip(ui.ctx(), &to, keys::Command::Redo));
    let label = aurora_i18n::tr!("outfit-studio-redo");
    let redo = widgets::help_tag(redo, p, label, to.as_deref().unwrap_or_default());
    if let Some(step) = steps.redo.filter(|_| redo.clicked() && !view.changing) {
        back_to(view, out, step);
    }
}

/// The name to save the look under, joined to its button in one track. The
/// button, or Enter in the field, saves what is worn to My Outfits, or asks
/// first when a look already has that name (`looks::ask_same_name`); it
/// takes the accent once it can save, the bar's one action then ready.
#[allow(clippy::too_many_arguments)]
fn save(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, out: &mut Out, field: f32, button: f32, label: bool) {
    let items: Vec<Uuid> = view.worn.iter().map(|w| w.item).filter(|id| !view.pinned.contains(id)).collect();
    let can_save = !st.save_name.trim().is_empty() && !items.is_empty() && !view.busy;
    let mut go = false;
    widgets::wide_button_track(ui, p, field + chrome(button), CELL, |ui, _| {
        ui.spacing_mut().item_spacing.x = CELL_GAP;
        let hint = aurora_i18n::tr!("outfit-studio-save-name");
        let name = widgets::search_text_edit(ui, p, &mut st.save_name, |edit| {
            edit.id(egui::Id::unique("outfit_studio_save_name"))
                .hint_text(hint)
                .desired_width(field)
                .min_size(Vec2::new(field, CELL))
                .align(egui::Align2::LEFT_CENTER)
        });
        let enter = name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let kind = if can_save {
            widgets::ActionKind::Primary
        } else {
            widgets::ActionKind::Flat
        };
        let text = aurora_i18n::tr!("outfit-studio-save");
        let tip = aurora_i18n::tr!("outfit-studio-save-tip");
        let face = widgets::action_button_if(
            ui,
            p,
            "device-floppy-filled",
            if label { text } else { "" },
            kind,
            Vec2::new(button, CELL),
            can_save,
        );
        let face = if label {
            face.on_hover_text(tip)
        } else {
            widgets::help_tag(face, p, text, tip)
        };
        go = (face.clicked() || enter) && can_save;
    });
    if !go {
        return;
    }
    let name = model::clip_name(st.save_name.trim());
    // a look of that name: the dialog asks whether to replace it
    if !looks::ask_same_name(st, view.inv(), &name) {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-saving", name = name.clone()), false));
        out.requests.push(Request::Plain(Action::SaveStaged { name, items, over: None }));
        st.save_name.clear();
    }
}

/// The camera's three views in one track, each named by its help tag with
/// its key; with their names beside the icons when the bar has room.
fn views(ui: &mut egui::Ui, p: &Palette, out: &mut Out, m: &Measures, fit: Fit) {
    let cell = Vec2::new(m.view(fit), CELL);
    let tip = aurora_i18n::tr!("outfit-studio-camera-tip");
    widgets::wide_button_track(ui, p, m.views(fit), CELL, |ui, _| {
        ui.spacing_mut().item_spacing.x = CELL_GAP;
        for (camera, icon, label) in views_list() {
            let detail = keys::tip(ui.ctx(), tip, keys::Command::Camera(camera));
            let clicked = if fit.view_labels {
                named_view(ui, p, cell, icon, label).on_hover_text(detail).clicked()
            } else {
                widgets::track_button(ui, p, cell, icon, (label, detail.as_str()), false, true).clicked()
            };
            if clicked {
                out.requests.push(Request::Camera(camera));
            }
        }
    });
}

/// A view's cell with its name beside its icon, drawn as
/// `widgets::track_button` draws an icon alone: quiet at rest, raised under
/// the pointer.
fn named_view(ui: &mut egui::Ui, p: &Palette, size: Vec2, icon: &str, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hover = ui.ctx().animate_bool(response.id.with("hover"), response.hovered());
    if hover > 0.0 {
        ui.painter()
            .rect_filled(rect, widgets::inner_radius(ui.visuals()), p.raised.gamma_multiply(0.5 * hover));
    }
    let ink = p.muted.lerp_to_gamma(p.ink, hover);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), egui::FontId::proportional(VIEW_FONT), ink);
    let left = rect.center().x - (VIEW_ICON + VIEW_ICON_GAP + galley.size().x) / 2.0;
    paint_glyph(
        ui,
        icon,
        Rect::from_center_size(pos2(left + VIEW_ICON / 2.0, rect.center().y), Vec2::splat(VIEW_ICON)),
        ink,
    );
    widgets::paint_row_text(ui.painter(), galley, left + VIEW_ICON + VIEW_ICON_GAP, rect.center().y, ink);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

/// The wardrobe's tabs in equal parts of the wardrobe column's width: drawn
/// in that column for the items and the looks, and over the whole window
/// for the categories, where they keep the column's width so that they stay
/// where they were when the tab changes.
pub(super) fn tabs(ui: &mut egui::Ui, p: &Palette, st: &mut State) {
    let room = ui.available_rect_before_wrap();
    if st.tab != 2 {
        st.tabs_width = room.width();
    }
    let column = if st.tabs_width > 0.0 { st.tabs_width } else { TABS_GUESS };
    let rect = Rect::from_min_size(room.min, Vec2::new(column.min(room.width()), HEIGHT));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        widgets::stretched_tabs(
            ui,
            p,
            &mut st.tab,
            &[
                (aurora_i18n::tr!("outfit-studio-items"), true),
                (aurora_i18n::tr!("outfit-studio-looks"), true),
                (aurora_i18n::tr!("outfit-studio-categories"), true),
            ],
        );
    });
    ui.add_space(4.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// About what the English labels take at the theme's sizes, with every
    /// worn piece pictured: no photos button.
    fn measures() -> Measures {
        Measures {
            undo: UNDO_LEAST,
            redo: HEIGHT,
            shuffle: SHUFFLE_GUESS,
            save: 144.0,
            view: 68.0,
            help: HEIGHT,
            always: 104.0,
            photos: None,
            gear: HEIGHT,
            tools: HEIGHT,
        }
    }

    /// Three worn pieces without a picture: "3 without a picture", or "3".
    fn with_photos() -> Measures {
        Measures {
            photos: Some((161.0, 53.0)),
            ..measures()
        }
    }

    const ALL: Fit = Fit {
        undo_label: true,
        save_label: true,
        view_labels: true,
        always_label: true,
        photos_label: true,
    };

    /// The bar laid out in `width`: what keeps its label, the field's width
    /// and where the save group starts and ends, from the bar's left edge.
    fn laid_out(width: f32, m: &Measures) -> (Fit, f32, f32, f32) {
        let fit = fit_width(width, m);
        let (field, at) = place(0.0, width, m.left(fit), width - m.right(fit), m.save_button(fit));
        (fit, field, at, at + field + chrome(m.save_button(fit)))
    }

    #[test]
    fn every_piece_keeps_its_label_on_a_maximised_window_and_the_group_sits_in_the_middle() {
        let (fit, field, at, end) = laid_out(1895.0, &with_photos());
        assert_eq!(fit, ALL);
        assert_eq!(field, FIELD_MAX);
        assert!(((at + end) / 2.0 - 1895.0 / 2.0).abs() < 0.01, "{at}..{end}");
    }

    #[test]
    fn as_the_window_opens_only_the_photos_button_keeps_its_count_alone() {
        // the window as it opens on a usual screen, 1170 wide, less its margins
        let (fit, field, ..) = laid_out(1150.0, &with_photos());
        assert_eq!(
            fit,
            Fit {
                photos_label: false,
                ..ALL
            }
        );
        assert!(field >= FIELD_ROOMY, "{field}");
        let (fit, field, ..) = laid_out(1150.0, &measures());
        assert_eq!(fit, ALL, "nothing to photograph: every label stays");
        assert!(field >= FIELD_ROOMY, "{field}");
    }

    #[test]
    fn at_the_least_window_size_always_add_and_the_views_keep_their_icons_alone() {
        // the window's least width, 980, less its margins
        let (fit, field, ..) = laid_out(960.0, &measures());
        assert_eq!(
            fit,
            Fit {
                photos_label: false,
                always_label: false,
                view_labels: false,
                ..ALL
            }
        );
        assert!(field >= FIELD_ROOMY, "{field}");
    }

    #[test]
    fn with_photos_to_take_at_the_least_size_undo_and_save_keep_their_labels() {
        let (fit, field, ..) = laid_out(960.0, &with_photos());
        assert_eq!(
            fit,
            Fit {
                photos_label: false,
                always_label: false,
                view_labels: false,
                ..ALL
            }
        );
        assert!(field >= FIELD_ROOMY, "{field}");
    }

    #[test]
    fn the_save_group_never_reaches_the_sides() {
        for m in [measures(), with_photos()] {
            let mut width = 960.0;
            while width <= 2400.0 {
                let (fit, field, at, end) = laid_out(width, &m);
                let (from, to) = (m.left(fit), width - m.right(fit));
                assert!(
                    at >= from + SIDE_GAP - 0.01,
                    "{width}: starts at {at}, the left side ends at {from}"
                );
                assert!(end <= to - SIDE_GAP + 0.01, "{width}: ends at {end}, the right side starts at {to}");
                assert!((FIELD_MIN..=FIELD_MAX).contains(&field), "{width}: field {field}");
                width += 7.0;
            }
        }
    }

    #[test]
    fn the_new_pieces_give_way_first_then_the_views_then_undo_then_save() {
        let m = measures();
        let narrow = fit_width(850.0, &m);
        assert_eq!(
            narrow,
            Fit {
                photos_label: false,
                always_label: false,
                view_labels: false,
                ..ALL
            }
        );
        let narrower = fit_width(740.0, &m);
        assert_eq!(
            narrower,
            Fit {
                undo_label: false,
                ..narrow
            }
        );
        let narrowest = fit_width(560.0, &m);
        assert_eq!(
            narrowest,
            Fit {
                undo_label: false,
                save_label: false,
                ..narrow
            }
        );
    }

    #[test]
    fn the_photos_button_takes_its_room_only_while_it_shows() {
        let fit = Fit {
            photos_label: false,
            ..ALL
        };
        assert_eq!(measures().photos(ALL), 0.0);
        assert_eq!(with_photos().photos(ALL), GAP + 161.0);
        assert_eq!(with_photos().photos(fit), GAP + 53.0);
        assert_eq!(with_photos().right(fit) - measures().right(fit), GAP + 53.0);
    }

    #[test]
    fn the_icon_track_of_the_views_is_as_wide_as_a_button_track() {
        // widgets::button_track: the buttons, 2 between them, the insets
        assert_eq!(track(3, CELL), 3.0 * CELL + 2.0 * 2.0 + 2.0 * widgets::TRACK_INSET);
        assert_eq!(CELL + 2.0 * widgets::TRACK_INSET, HEIGHT);
    }
}
