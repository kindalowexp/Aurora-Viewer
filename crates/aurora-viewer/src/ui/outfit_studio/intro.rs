//! The Outfit Studio's first-run help: a compact card at the top of the
//! look's column, three steps and the keys, until the user closes it
//! (`Data::intro_seen`, kept on this computer only); the "?" at the end of
//! the top bar shows it again. Aurora's own, like the window. In a short
//! window (the size the Studio opens at) the keys fold behind a keyboard
//! button of the card's title row, so the card leaves the look most of its
//! column.

use super::*;

/// From this width inside the card on, the three steps stand side by
/// side; below it, one under the other.
const ACROSS: f32 = 460.0;
/// A step's icon square.
const ICON: f32 = 22.0;
/// Between two columns of steps.
const COLUMN_GAP: f32 = 12.0;
/// From this height of the look's column on, the keys always show under
/// the steps; below it, they show only once the keyboard button of the
/// title row is pressed.
const TALL: f32 = 720.0;

/// Whether the card shows: never dismissed yet, or asked for again.
pub(super) fn showing(data: &Data, st: &State) -> bool {
    !data.intro_seen || st.intro_open
}

/// Hides the card; the first time, for good.
pub(super) fn dismiss(data: &Data, st: &mut State, out: &mut Out) {
    st.intro_open = false;
    if !data.intro_seen {
        out.edits.push(Edit::IntroSeen);
    }
}

/// The top bar's "?": shows the card again, or hides it.
pub(super) fn help_button(ui: &mut egui::Ui, p: &Palette, data: &Data, st: &mut State, out: &mut Out) {
    if widgets::action_button(ui, p, "help-circle-filled", "", widgets::ActionKind::Flat, Vec2::new(30.0, 30.0))
        .on_hover_text(aurora_i18n::tr!("outfit-studio-intro-show"))
        .clicked()
    {
        if showing(data, st) {
            dismiss(data, st, out);
        } else {
            st.intro_open = true;
        }
    }
}

/// The card, in the look's column. Drawn before the look, it takes a row
/// at the top of the column and leaves the look the room under it, so it
/// covers no place. Drawn after the look, it can only lie over it: then the
/// look is dimmed behind it and takes no click while it is up.
pub(super) fn card(ui: &mut egui::Ui, p: &Palette, data: &Data, st: &mut State, out: &mut Out) {
    if !showing(data, st) {
        return;
    }
    let tall = ui.max_rect().height() >= TALL;
    // nothing laid out in the column yet: the card has its own row
    if ui.cursor().top() - ui.max_rect().top() < 1.0 {
        face(ui, p, data, st, out, tall);
        ui.add_space(6.0);
        return;
    }
    let area = ui.min_rect();
    ui.painter()
        .rect_filled(area, ui.visuals().window_corner_radius, p.panel.gamma_multiply(0.82));
    ui.interact(area, egui::Id::unique("outfit_studio_intro_veil"), Sense::click_and_drag());
    let room = Rect::from_min_max(area.min + Vec2::new(8.0, 32.0), pos2(area.right() - 8.0, area.bottom()));
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(room).id_salt("outfit_studio_intro"));
    face(&mut over, p, data, st, out, tall);
}

/// The card itself, as wide as its room: the title and the cross that
/// closes it, the three steps, the keys. Not `tall`, the keys show only
/// while the title row's keyboard button is lit (kept for the session).
fn face(ui: &mut egui::Ui, p: &Palette, data: &Data, st: &mut State, out: &mut Out, tall: bool) {
    let keys_id = egui::Id::unique("outfit_studio_intro_keys");
    let mut keys_open = ui.ctx().data(|d| d.get_temp::<bool>(keys_id)).unwrap_or(false);
    widgets::notice(ui, p, widgets::NoticeKind::Question, |ui| {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(aurora_i18n::tr!("outfit-studio-intro-title"))
                    .size(13.5)
                    .strong()
                    .color(p.ink),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::icon_button(ui, p, "x", aurora_i18n::tr!("outfit-studio-intro-done"), true) {
                    dismiss(data, st, out);
                }
                if !tall && widgets::icon_toggle(ui, p, "keyboard-filled", aurora_i18n::tr!("outfit-studio-intro-keys"), keys_open) {
                    keys_open = !keys_open;
                    ui.ctx().data_mut(|d| d.insert_temp(keys_id, keys_open));
                }
            });
        });
        let steps = [
            ("drag-drop", aurora_i18n::tr!("outfit-studio-intro-drag")),
            ("Inv_LookFolderClosed", aurora_i18n::tr!("outfit-studio-intro-look")),
            ("arrow-back-up", aurora_i18n::tr!("outfit-studio-intro-undo")),
        ];
        if ui.available_width() >= ACROSS {
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                ui.columns(steps.len(), |columns| {
                    for (column, (icon, text)) in columns.iter_mut().zip(steps) {
                        step(column, p, icon, text);
                    }
                });
            });
        } else {
            for (icon, text) in steps {
                step(ui, p, icon, text);
            }
        }
        // the keys' names are cut out of their caps in the colour of the
        // window under the card's light tint
        if tall || keys_open {
            keys::strip(ui, p, p.panel);
        }
    });
}

/// A step: its icon on a square of the accent, then its words.
fn step(ui: &mut egui::Ui, p: &Palette, icon: &str, text: &str) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
        ui.painter()
            .rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, p.violet.gamma_multiply(0.24));
        paint_glyph(ui, icon, rect.shrink(4.0), p.violet_light);
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.ink)).wrap());
    });
}
