//! The panel of the alpha drawing (`app::alpha_paint`), the Studio set
//! aside: the world stays in view, the panel stands at its left. From top
//! to bottom in the order the work goes: the brush, what is shown of the
//! avatar meanwhile, Undo and the views, then the name and Save with its
//! price on the button. The brush's ring follows the pointer on the body.
//!
//! Escape cancels (it asks first once something is painted), Ctrl+Z and
//! Ctrl+Y undo and redo, `[` and `]` change the brush's size, while no text
//! field has the keyboard. As in the photo mode, the app asks first whether
//! a press is the panel's (`takes_key`).

use super::*;
use crate::alpha_paint::aside::Clothes;
use crate::alpha_paint::canvas::Brush;
use crate::alpha_paint::show::Look;
use crate::keybinds::{Binding, Input, Mods};
use winit::keyboard::KeyCode;

/// The panel's width, and its room to the bars.
const WIDTH: f32 = 312.0;
const GAP: f32 = 16.0;
const NEWS_WIDTH: f32 = 240.0;
const MARGIN: i8 = 14;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 30.0;
const SAVE_HEIGHT: f32 = 38.0;
const HINT_SIZE: f32 = 11.5;
/// The brush's least and largest reach (m), and what a press of its keys
/// changes it by.
pub const RADIUS: std::ops::RangeInclusive<f32> = 0.004..=0.15;
const KEY_STEP: f32 = 1.2;

/// What the panel shows, and the settings it changes in place.
pub struct PaintPanel<'a> {
    /// The card the alpha is for; none for an alpha of its own.
    pub card: Option<&'a str>,
    pub brush: &'a mut Brush,
    pub look: &'a mut Look,
    pub clothes: &'a mut Clothes,
    pub name: &'a mut String,
    pub wear: &'a mut bool,
    /// The part of the body in view (`shape_editor::camera::view`'s groups).
    pub part: usize,
    /// The parts of the body painted, and those still to pay for.
    pub painted: usize,
    pub to_pay: usize,
    /// The price of one texture, when it is known, and the money there is.
    pub price: Option<i32>,
    pub balance: Option<i32>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// The body can be painted; or its skin is still on its way.
    pub ready: bool,
    pub waiting: bool,
    /// The last press met no skin.
    pub missed: bool,
    /// Being saved: how far it is.
    pub saving: Option<&'a str>,
    pub error: &'a str,
    /// Cancel was asked with something painted.
    pub leaving: bool,
    /// The keys are the panel's: no web page has them.
    pub keys: bool,
}

/// What the panel asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaintAction {
    Undo,
    Redo,
    Clear,
    Camera(CameraView),
    /// Another part of the body in view.
    Part(usize),
    Save,
    /// Keep it as pictures on this computer.
    Picture,
    Cancel,
    /// Cancel, though something is painted.
    Discard,
    /// Not cancelled after all.
    Stay,
}

fn binding(code: KeyCode, ctrl: bool) -> Binding {
    Binding {
        input: Input::key(code),
        ctrl,
        shift: false,
        alt: false,
    }
}

/// The panel, drawn; what the user asked.
pub fn show(ctx: &egui::Context, p: &Palette, panel: &mut PaintPanel) -> Option<PaintAction> {
    // egui lets go of a text field on Escape before the panel looks: that
    // Escape was the field's (as `build::ui`)
    let typing = egui::Id::unique("outfit_studio_paint_typing");
    let pass = ctx.cumulative_pass_nr_for(egui::ViewportId::ROOT);
    let typed = ctx.data(|d| d.get_temp::<u64>(typing)).is_some_and(|typed| typed + 1 == pass);
    if ctx.text_edit_focused() {
        ctx.data_mut(|d| d.insert_temp(typing, pass));
    }
    let left_field = typed && ctx.input(|i| i.key_pressed(egui::Key::Escape));
    let key = if panel.keys && !left_field && keyboard_free(ctx) {
        take_keys(ctx, panel)
    } else {
        None
    };
    let room = crate::ui::layout::work_area(ctx);
    let mut action = None;
    let shown = egui::Area::new(egui::Id::unique("outfit_studio_paint"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .fixed_pos(room.left_top() + Vec2::splat(GAP))
        .show(ctx, |ui| {
            widgets::overlay(ui, p, egui::Margin::same(MARGIN), |ui| {
                let height = (room.height() - 2.0 * GAP - 2.0 * f32::from(MARGIN)).max(120.0);
                ui.set_width(WIDTH - 2.0 * f32::from(MARGIN));
                // (an area gives its content the size of the frame before)
                ui.set_max_height(height);
                crate::ui::scroll_area::ScrollArea::vertical()
                    .id_salt("outfit_studio_paint_scroll")
                    .max_height(height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| action = body(ui, p, panel));
            });
        });
    news(ctx, p, panel, shown.response.rect.right_top() + Vec2::new(GAP / 2.0, 0.0));
    action.or(key)
}

/// What the skin has to say, beside the panel: it comes and goes with the
/// strokes, and must not move the buttons meanwhile nor take a stroke.
fn news(ctx: &egui::Context, p: &Palette, panel: &PaintPanel, at: egui::Pos2) {
    if !panel.waiting && panel.ready && !panel.missed {
        return;
    }
    egui::Area::new(egui::Id::unique("outfit_studio_paint_news"))
        .order(egui::Order::Foreground)
        .interactable(false)
        .fade_in(false)
        .fixed_pos(at)
        .show(ctx, |ui| {
            widgets::overlay(ui, p, egui::Margin::same(MARGIN), |ui| {
                ui.set_width(NEWS_WIDTH);
                if panel.waiting {
                    progress(ui, p, aurora_i18n::tr!("outfit-studio-paint-waiting"));
                } else if panel.ready {
                    note(ui, p, aurora_i18n::tr!("outfit-studio-paint-missed"));
                } else {
                    note(ui, p, aurora_i18n::tr!("outfit-studio-paint-no-body"));
                }
            });
        });
}

fn body(ui: &mut egui::Ui, p: &Palette, panel: &mut PaintPanel) -> Option<PaintAction> {
    ui.spacing_mut().item_spacing.y = 9.0;
    let mut action = None;
    heading(ui, p, panel.card);
    let busy = panel.saving.is_some();
    ui.add_enabled_ui(!busy && !panel.leaving, |ui| {
        brush(ui, p, panel.brush);
        widgets::divider(ui, p);
        look(ui, p, panel);
        widgets::divider(ui, p);
        action = steps(ui, p, panel);
        widgets::divider(ui, p);
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-paint-name"))
                .size(12.0)
                .color(p.muted),
        );
        let width = ui.available_width();
        widgets::search_text_edit(ui, p, panel.name, |edit| edit.desired_width(width));
        widgets::switch_labeled_wrapped(
            ui,
            p,
            panel.wear,
            RichText::new(aurora_i18n::tr!("outfit-studio-paint-wear")).size(12.5).color(p.ink),
        );
    });
    if let Some(done) = panel.saving {
        progress(ui, p, done);
    }
    if !panel.error.is_empty() {
        note(ui, p, panel.error);
    }
    if panel.leaving {
        note(ui, p, aurora_i18n::tr!("outfit-studio-paint-leave"));
        let answer = leave(ui, p);
        // in view in a low window too
        ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
        return answer.or(action);
    }
    action.or(end(ui, p, panel, busy))
}

fn heading(ui: &mut egui::Ui, p: &Palette, card: Option<&str>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        paint_glyph(ui, "brush", icon, p.violet_light);
        ui.label(
            RichText::new(aurora_i18n::tr!("outfit-studio-paint-title"))
                .size(13.5)
                .strong()
                .color(p.ink),
        );
    });
    let text = match card {
        Some(card) => aurora_i18n::tr!("outfit-studio-paint-for", name = card),
        None => aurora_i18n::tr!("outfit-studio-paint-alone").to_owned(),
    };
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.muted)).wrap());
}

fn note(ui: &mut egui::Ui, p: &Palette, text: &str) {
    widgets::notice(ui, p, widgets::NoticeKind::Warning, |ui| {
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.ink)).wrap());
    });
}

fn progress(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.horizontal(|ui| {
        ui.add(egui::Spinner::new().size(14.0).color(p.violet_light));
        ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.ink)).wrap());
    });
}

/// A setting's name at the left, its slider at the right.
fn slider_row(ui: &mut egui::Ui, p: &Palette, label: &str, slider: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        let name = egui::Label::new(RichText::new(label).size(12.5).color(p.ink)).truncate();
        ui.allocate_ui_with_layout(Vec2::new(66.0, 18.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(66.0);
            ui.add(name);
        });
        ui.spacing_mut().slider_width = (ui.available_width() - 74.0).max(60.0);
        slider(ui);
    });
}

fn brush(ui: &mut egui::Ui, p: &Palette, brush: &mut Brush) {
    let mut mode = usize::from(brush.erase);
    if widgets::segmented(
        ui,
        p,
        &mut mode,
        &[
            (aurora_i18n::tr!("outfit-studio-paint-brush"), true),
            (aurora_i18n::tr!("outfit-studio-paint-eraser"), true),
        ],
    ) {
        brush.erase = mode == 1;
    }
    slider_row(ui, p, aurora_i18n::tr!("outfit-studio-paint-size"), |ui| {
        let mut across = brush.radius * 200.0;
        let range = RADIUS.start() * 200.0..=RADIUS.end() * 200.0;
        let slider = egui::Slider::new(&mut across, range)
            .logarithmic(true)
            .max_decimals(1)
            .suffix(" cm");
        if ui.add(slider).changed() {
            brush.radius = (across / 200.0).clamp(*RADIUS.start(), *RADIUS.end());
        }
    });
    slider_row(ui, p, aurora_i18n::tr!("outfit-studio-paint-soft"), |ui| {
        let mut soft = ((1.0 - brush.hard) * 100.0).round();
        if ui
            .add(egui::Slider::new(&mut soft, 0.0..=100.0).max_decimals(0).suffix(" %"))
            .changed()
        {
            brush.hard = 1.0 - soft / 100.0;
        }
    });
    let text = RichText::new(aurora_i18n::tr!("outfit-studio-paint-both-sides"))
        .size(12.5)
        .color(p.ink);
    widgets::switch_labeled_wrapped(ui, p, &mut brush.both_sides, text);
    ui.add(
        egui::Label::new(
            RichText::new(aurora_i18n::tr!("outfit-studio-paint-both-sides-tip"))
                .size(HINT_SIZE)
                .color(p.muted),
        )
        .wrap(),
    );
}

fn look(ui: &mut egui::Ui, p: &Palette, panel: &mut PaintPanel) {
    let muted = |text: &str| RichText::new(text.to_owned()).size(12.0).color(p.muted);
    ui.label(muted(aurora_i18n::tr!("outfit-studio-paint-shown")));
    let mut mode = usize::from(panel.look.red);
    if widgets::segmented(
        ui,
        p,
        &mut mode,
        &[
            (aurora_i18n::tr!("outfit-studio-paint-shown-gone"), true),
            (aurora_i18n::tr!("outfit-studio-paint-shown-red"), true),
        ],
    ) {
        panel.look.red = mode == 1;
    }
    ui.label(muted(aurora_i18n::tr!("outfit-studio-paint-clothes")));
    let mut choices = vec![(Clothes::All, aurora_i18n::tr!("outfit-studio-paint-clothes-all"))];
    if panel.card.is_some() {
        choices.push((Clothes::Piece, aurora_i18n::tr!("outfit-studio-paint-clothes-piece")));
    }
    choices.push((Clothes::None, aurora_i18n::tr!("outfit-studio-paint-clothes-none")));
    let options: Vec<(&str, bool)> = choices.iter().map(|(_, label)| (*label, true)).collect();
    let mut chosen = choices.iter().position(|(clothes, _)| clothes == panel.clothes).unwrap_or(0);
    if widgets::segmented(ui, p, &mut chosen, &options)
        && let Some((clothes, _)) = choices.get(chosen)
    {
        *panel.clothes = *clothes;
    }
    let text = RichText::new(aurora_i18n::tr!("outfit-studio-paint-whole")).size(12.5).color(p.ink);
    widgets::switch_labeled_wrapped(ui, p, &mut panel.look.whole, text);
}

fn steps(ui: &mut egui::Ui, p: &Palette, panel: &PaintPanel) -> Option<PaintAction> {
    let mut action = None;
    let size = Vec2::new(((ui.available_width() - 2.0 * BUTTON_GAP) / 3.0).floor(), BUTTON_HEIGHT);
    let parts = [
        (0, aurora_i18n::tr!("outfit-studio-paint-part-all")),
        (1, aurora_i18n::tr!("outfit-studio-paint-part-head")),
        (7, aurora_i18n::tr!("outfit-studio-paint-part-upper")),
        (8, aurora_i18n::tr!("outfit-studio-paint-part-lower")),
    ];
    let mut chosen = parts.iter().position(|(part, _)| *part == panel.part).unwrap_or(0);
    if widgets::segmented(ui, p, &mut chosen, &parts.map(|(_, label)| (label, true)))
        && let Some((part, _)) = parts.get(chosen)
    {
        action = Some(PaintAction::Part(*part));
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        for (view, icon, label) in [
            (CameraView::Front, "user-circle", aurora_i18n::tr!("outfit-studio-camera-front")),
            (CameraView::Side, "user-square", aurora_i18n::tr!("outfit-studio-camera-side")),
            (CameraView::Back, "user", aurora_i18n::tr!("outfit-studio-camera-back")),
        ] {
            if widgets::action_button(ui, p, icon, label, widgets::ActionKind::Flat, size).clicked() {
                action = Some(PaintAction::Camera(view));
            }
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        for (asked, icon, label, on) in [
            (
                PaintAction::Undo,
                "arrow-back-up",
                aurora_i18n::tr!("outfit-studio-undo"),
                panel.can_undo,
            ),
            (
                PaintAction::Redo,
                "arrow-forward-up",
                aurora_i18n::tr!("outfit-studio-redo"),
                panel.can_redo,
            ),
            (
                PaintAction::Clear,
                "trash-filled",
                aurora_i18n::tr!("outfit-studio-paint-clear"),
                panel.painted > 0,
            ),
        ] {
            if widgets::action_button_if(ui, p, icon, label, widgets::ActionKind::Flat, size, on).clicked() {
                action = Some(asked);
            }
        }
    });
    ui.add(
        egui::Label::new(
            RichText::new(aurora_i18n::tr!("outfit-studio-paint-camera-tip"))
                .size(HINT_SIZE)
                .color(p.muted),
        )
        .wrap(),
    );
    action
}

/// Save with its price, Save as a picture, Cancel.
fn end(ui: &mut egui::Ui, p: &Palette, panel: &PaintPanel, busy: bool) -> Option<PaintAction> {
    let mut action = None;
    let full = Vec2::new(ui.available_width(), SAVE_HEIGHT);
    let named = !crate::alpha_paint::save::clean_name(panel.name).is_empty();
    let total = panel.price.map(|price| price * panel.to_pay as i32);
    let affordable = match (total, panel.balance) {
        (Some(total), Some(balance)) => total <= balance,
        _ => true,
    };
    let label = match total {
        _ if panel.painted == 0 => aurora_i18n::tr!("outfit-studio-paint-save").to_owned(),
        Some(0) => aurora_i18n::tr!("outfit-studio-paint-save-free").to_owned(),
        Some(total) => aurora_i18n::tr!("outfit-studio-paint-save-for", cost = total),
        None => aurora_i18n::tr!("outfit-studio-paint-save").to_owned(),
    };
    let able = !busy && panel.painted > 0 && named && total.is_some() && affordable;
    let resp = widgets::action_button_if(ui, p, "device-floppy-filled", &label, widgets::ActionKind::Primary, full, able);
    let why = if panel.painted == 0 {
        aurora_i18n::tr!("outfit-studio-paint-nothing")
    } else if !named {
        aurora_i18n::tr!("outfit-studio-paint-name-first")
    } else if total.is_none() {
        aurora_i18n::tr!("outfit-studio-paint-no-price")
    } else if !affordable {
        aurora_i18n::tr!("outfit-studio-paint-no-money")
    } else {
        ""
    };
    if resp.clicked() {
        action = Some(PaintAction::Save);
    }
    let line = if why.is_empty() {
        aurora_i18n::tr!(
            "outfit-studio-paint-price",
            count = panel.painted,
            price = panel.price.unwrap_or_default()
        )
    } else {
        why.to_owned()
    };
    ui.add(egui::Label::new(RichText::new(line).size(HINT_SIZE).color(p.muted)).wrap());
    let half = Vec2::new(((full.x - BUTTON_GAP) / 2.0).floor(), BUTTON_HEIGHT);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        let picture = widgets::action_button_if(
            ui,
            p,
            "photo-filled",
            aurora_i18n::tr!("outfit-studio-paint-picture"),
            widgets::ActionKind::Flat,
            half,
            !busy && panel.painted > 0,
        );
        if picture.on_hover_text(aurora_i18n::tr!("outfit-studio-paint-picture-tip")).clicked() {
            action = Some(PaintAction::Picture);
        }
        let escape = binding(KeyCode::Escape, false);
        let cancel = aurora_i18n::tr!("outfit-studio-photo-cancel");
        if widgets::action_button_keyed(ui, p, "x", cancel, widgets::ActionKind::Flat, half, !busy, Some(&escape)).clicked() {
            action = Some(PaintAction::Cancel);
        }
    });
    action
}

fn leave(ui: &mut egui::Ui, p: &Palette) -> Option<PaintAction> {
    let mut action = None;
    let half = Vec2::new(((ui.available_width() - BUTTON_GAP) / 2.0).floor(), BUTTON_HEIGHT);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = BUTTON_GAP;
        let keep = aurora_i18n::tr!("outfit-studio-paint-stay");
        if widgets::action_button(ui, p, "brush", keep, widgets::ActionKind::Primary, half).clicked() {
            action = Some(PaintAction::Stay);
        }
        let away = aurora_i18n::tr!("outfit-studio-paint-discard");
        if widgets::action_button(ui, p, "trash-filled", away, widgets::ActionKind::Flat, half).clicked() {
            action = Some(PaintAction::Discard);
        }
    });
    action
}

/// The brush's reach around the pointer, `radius` in points.
pub fn ring(ctx: &egui::Context, p: &Palette, at: egui::Pos2, radius: f32, brush: &Brush, down: bool) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let colour = if brush.erase { p.ink } else { p.violet_light };
    let line = if down { 2.0 } else { 1.5 };
    // dark under light: seen on any skin
    painter.circle_stroke(at, radius + 1.0, egui::Stroke::new(line, p.navy.gamma_multiply(0.6)));
    painter.circle_stroke(at, radius, egui::Stroke::new(line, colour));
    if brush.hard < 0.95 {
        painter.circle_stroke(at, radius * brush.hard, egui::Stroke::new(1.0, colour.gamma_multiply(0.5)));
    }
}

/// What a press does while drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Cancel,
    Undo,
    Redo,
    Smaller,
    Larger,
}

fn key_of(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<Key> {
    match (key, ctrl, shift, alt) {
        (egui::Key::Escape, false, false, false) => Some(Key::Cancel),
        (egui::Key::Z, true, false, false) => Some(Key::Undo),
        (egui::Key::Y, true, false, false) | (egui::Key::Z, true, true, false) => Some(Key::Redo),
        (egui::Key::OpenBracket, false, false, false) => Some(Key::Smaller),
        (egui::Key::CloseBracket, false, false, false) => Some(Key::Larger),
        _ => None,
    }
}

fn egui_key(code: KeyCode) -> Option<egui::Key> {
    match code {
        KeyCode::Escape => Some(egui::Key::Escape),
        KeyCode::KeyZ => Some(egui::Key::Z),
        KeyCode::KeyY => Some(egui::Key::Y),
        KeyCode::BracketLeft => Some(egui::Key::OpenBracket),
        KeyCode::BracketRight => Some(egui::Key::CloseBracket),
        _ => None,
    }
}

fn keyboard_free(ctx: &egui::Context) -> bool {
    !ctx.text_edit_focused() && !egui::Popup::is_any_open(ctx)
}

/// Whether the drawing takes this press, asked by the app before the
/// world's bindings see it.
pub fn takes_key(ctx: &egui::Context, code: KeyCode, mods: Mods) -> bool {
    egui_key(code)
        .and_then(|key| key_of(key, mods.ctrl, mods.shift, mods.alt))
        .is_some()
        && keyboard_free(ctx)
}

/// Takes this frame's presses out of egui's input; the brush's own are done
/// at once, the first of the others is given back.
fn take_keys(ctx: &egui::Context, panel: &mut PaintPanel) -> Option<PaintAction> {
    let mut keys = Vec::new();
    ctx.input_mut(|i| {
        i.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                repeat,
                ..
            } = event
            else {
                return true;
            };
            let ctrl = modifiers.command || modifiers.ctrl;
            let Some(asked) = key_of(*key, ctrl, modifiers.shift, modifiers.alt) else {
                return true;
            };
            if !*repeat || asked != Key::Cancel {
                keys.push(asked);
            }
            false
        });
    });
    if panel.saving.is_some() {
        return None;
    }
    let mut action = None;
    for key in keys {
        let asked = match key {
            Key::Smaller | Key::Larger => {
                let by = if key == Key::Larger { KEY_STEP } else { 1.0 / KEY_STEP };
                panel.brush.radius = (panel.brush.radius * by).clamp(*RADIUS.start(), *RADIUS.end());
                continue;
            }
            Key::Cancel if panel.leaving => PaintAction::Stay,
            Key::Cancel => PaintAction::Cancel,
            Key::Undo if panel.can_undo => PaintAction::Undo,
            Key::Redo if panel.can_redo => PaintAction::Redo,
            Key::Undo | Key::Redo => continue,
        };
        action = action.or(Some(asked));
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_the_drawing() {
        use egui::Key as K;
        assert_eq!(key_of(K::Escape, false, false, false), Some(Key::Cancel));
        assert_eq!(key_of(K::Escape, false, true, false), None, "Shift+Esc stays the world's");
        assert_eq!(key_of(K::Z, true, false, false), Some(Key::Undo));
        assert_eq!(key_of(K::Z, true, true, false), Some(Key::Redo));
        assert_eq!(key_of(K::Y, true, false, false), Some(Key::Redo));
        assert_eq!(key_of(K::Z, false, false, false), None);
        assert_eq!(key_of(K::OpenBracket, false, false, false), Some(Key::Smaller));
    }

    fn drawn(change: impl Fn(&mut PaintPanel)) -> Option<PaintAction> {
        let ctx = egui::Context::default();
        let theme = crate::theme::Theme::default();
        theme.apply(&ctx, 1.0);
        let p = theme.palette();
        let (mut brush, mut look, mut clothes) = (Brush::default(), Look::default(), Clothes::All);
        let (mut name, mut wear) = ("Tilda alpha".to_owned(), true);
        let mut asked = None;
        let _ = crate::ui::login::test_output(ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut panel = PaintPanel {
                card: Some("Tilda Dress"),
                brush: &mut brush,
                look: &mut look,
                clothes: &mut clothes,
                name: &mut name,
                wear: &mut wear,
                part: 7,
                painted: 2,
                to_pay: 2,
                price: Some(10),
                balance: Some(500),
                can_undo: true,
                can_redo: false,
                ready: true,
                waiting: false,
                missed: false,
                saving: None,
                error: "",
                leaving: false,
                keys: true,
            };
            change(&mut panel);
            asked = show(ui.ctx(), &p, &mut panel);
        }));
        asked
    }

    #[test]
    fn the_panel_draws_in_every_state() {
        assert_eq!(drawn(|_| {}), None);
        assert_eq!(drawn(|panel| panel.painted = 0), None);
        assert_eq!(drawn(|panel| panel.saving = Some("…")), None);
        assert_eq!(drawn(|panel| panel.leaving = true), None);
        assert_eq!(
            drawn(|panel| {
                panel.ready = false;
                panel.card = None;
                panel.price = None;
                panel.error = "no";
            }),
            None
        );
    }
}
