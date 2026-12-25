//! The photo mode of an item (`photo_mode`), laid out like a camera's
//! viewfinder. The square the photo takes (the window's height of view,
//! `Camera::photo_proj`) stays clear over the world, with the rule of
//! thirds and the corner marks of a viewfinder, and the rest of the screen
//! is veiled; the item's name rides the top of the square, under the bars.
//! The controls stand beside the square, or over its bottom on a screen
//! that leaves no room beside it: how to move the camera (the viewer's
//! usual camera, as the photo viewfinder's key list words it), why the last
//! photo failed, and Take, Frame it again and Cancel with their keys.
//!
//! In a run of photos in one go (`photos.rs`) the caption counts the pieces
//! ("3 of 12" before the name), a bar over the hints shows how far the run
//! has come and that each photo is taken by itself once the camera rests,
//! and Skip and Stop stand where Frame it again and Cancel do. Take still
//! takes the framed piece at once, and Escape stops the run.
//!
//! Enter takes and Escape cancels while no text field has the keyboard and
//! no menu is open. The press reaches the app's key handling before the
//! next frame reads it through egui, so the app asks first ([`takes_key`])
//! and keeps the press from the world: Enter does not also open the nearby
//! chat, Escape does not also put the camera being framed back behind the
//! avatar. The Studio's own keys (`keys.rs`) are not read meanwhile: they
//! are claimed only on the frames its window is drawn, and the photo mode
//! sets the window aside.

use super::*;
use crate::keybinds::{Binding, Input, Mods};
use winit::keyboard::KeyCode;

/// Room between the square and the controls, and between them and the bars.
const GAP: f32 = 16.0;
/// The controls' column beside the square: its least width (below it they
/// go over the square's bottom) and its widest.
const COLUMN_MIN: f32 = 168.0;
const COLUMN_MAX: f32 = 280.0;
/// The widest the controls are over the square's bottom.
const BAR_MAX: f32 = 440.0;
/// The glass's margin around the controls.
const MARGIN: i8 = 14;
/// Room between two buttons of a row.
const BUTTON_GAP: f32 = 8.0;
/// Frame it again and Cancel share a row of the column from this width.
const PAIR_MIN: f32 = 236.0;
const TAKE_HEIGHT: f32 = 38.0;
const BUTTON_HEIGHT: f32 = 30.0;
/// The size of the camera hints' text.
const HINT_SIZE: f32 = 11.5;
/// The corner marks: their inset from the square's edges, and their arms.
const CORNER_INSET: f32 = 14.0;
const CORNER_ARM: f32 = 26.0;
/// How long the shutter's flash takes to fade, in seconds.
const FLASH: f32 = 0.25;

/// Where the photo mode's parts go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    /// The square the photo takes.
    square: Rect,
    /// The part of the square the bars leave in view: the caption rides
    /// its top, and the controls its bottom when there is no column.
    clear: Rect,
    /// The column beside the square the controls stand in, between the
    /// bars; none when the screen leaves too little room beside the square.
    column: Option<Rect>,
}

/// The layout on `screen`, `room` being what the bars leave
/// (`ui::layout::work_area`). The square is centred, its side the screen's
/// height (its width on a screen taller than wide), as the photo frames it.
fn layout(screen: Rect, room: Rect) -> Layout {
    let side = screen.height().min(screen.width());
    let square = Rect::from_center_size(screen.center(), Vec2::splat(side));
    let top = room.top().max(square.top());
    let bottom = room.bottom().min(square.bottom()).max(top);
    let clear = Rect::from_min_max(pos2(square.left(), top), pos2(square.right(), bottom));
    let width = (screen.right() - square.right() - 2.0 * GAP).min(COLUMN_MAX);
    let column = (width >= COLUMN_MIN).then(|| {
        Rect::from_min_max(
            pos2(square.right() + GAP, top + GAP),
            pos2(square.right() + GAP + width, (bottom - GAP).max(top + GAP)),
        )
    });
    Layout { square, clear, column }
}

/// The photo mode, drawn; what the user asked, by a click or a key.
/// `taking`: the photo is being drawn or saved, nothing can be asked.
/// `run`: the photos in one go, if this photo is one of them.
pub(super) fn show(
    ctx: &egui::Context,
    p: &Palette,
    name: &str,
    taking: bool,
    error: &str,
    run: Option<&model::photo_batch::Batch>,
) -> Option<PhotoAction> {
    let screen = ctx.content_rect();
    let at = layout(screen, crate::ui::layout::work_area(ctx));
    paint_viewfinder(ctx, p, screen, at.square, taking);
    caption(ctx, p, at.clear, name, run);
    // the keys first: a focused button of the bar must not also click
    // with Enter
    let key = if keyboard_free(ctx) { take_keys(ctx) } else { None };
    // Escape stops a run, as its Stop button does
    let key = key.map(|action| match action {
        PhotoAction::Cancel if run.is_some() => PhotoAction::Stop,
        action => action,
    });
    let clicked = controls(ctx, p, &at, taking, error, run);
    // nothing is asked while the photo is drawn: the camera stays put
    clicked.or(key).filter(|_| !taking)
}

/// The viewfinder, under every window: the veil around the square, its
/// edge, the rule of thirds, the corner marks, and the shutter's flash
/// (the photo never shows the interface).
fn paint_viewfinder(ctx: &egui::Context, p: &Palette, screen: Rect, square: Rect, taking: bool) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    let veil = p.navy.gamma_multiply(0.6);
    for part in [
        Rect::from_min_max(screen.min, pos2(square.left(), screen.bottom())),
        Rect::from_min_max(pos2(square.right(), screen.top()), screen.max),
        Rect::from_min_max(pos2(square.left(), screen.top()), pos2(square.right(), square.top())),
        Rect::from_min_max(pos2(square.left(), square.bottom()), pos2(square.right(), screen.bottom())),
    ] {
        if part.is_positive() {
            painter.rect_filled(part, 0.0, veil);
        }
    }
    let flash = ctx.animate_bool_with_time(egui::Id::unique("outfit_studio_photo_flash"), taking, FLASH);
    if taking && flash < 1.0 {
        painter.rect_filled(square, 0.0, p.ink.gamma_multiply(0.3 * (1.0 - flash)));
    }
    let thirds = egui::Stroke::new(1.0, p.ink.gamma_multiply(0.18));
    for i in 1..3 {
        let f = i as f32 / 3.0;
        let x = square.left() + square.width() * f;
        let y = square.top() + square.height() * f;
        painter.line_segment([pos2(x, square.top()), pos2(x, square.bottom())], thirds);
        painter.line_segment([pos2(square.left(), y), pos2(square.right(), y)], thirds);
    }
    painter.rect_stroke(
        square,
        0.0,
        egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.7)),
        egui::StrokeKind::Inside,
    );
    let mark = if taking { p.violet_light } else { p.ink.gamma_multiply(0.55) };
    let corner = egui::Stroke::new(2.0, mark);
    let r = square.shrink(CORNER_INSET);
    for (at, dx, dy) in [
        (r.left_top(), 1.0, 1.0),
        (r.right_top(), -1.0, 1.0),
        (r.left_bottom(), 1.0, -1.0),
        (r.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([at, at + Vec2::new(CORNER_ARM * dx, 0.0)], corner);
        painter.line_segment([at, at + Vec2::new(0.0, CORNER_ARM * dy)], corner);
    }
}

/// The item's name over the top of the square, under the bars, after what
/// the photo is for: the Studio, or in a run the piece's number ("3 of
/// 12"); a name too long for the square ends with "…", the whole name on
/// hover.
fn caption(ctx: &egui::Context, p: &Palette, clear: Rect, name: &str, run: Option<&model::photo_batch::Batch>) {
    let width = (clear.width() - 2.0 * GAP - 24.0).max(120.0);
    let label = match run {
        Some(run) => aurora_i18n::tr!("outfit-studio-photos-progress", number = run.number(), count = run.len()),
        None => aurora_i18n::tr!("outfit-studio-photo-mode").to_string(),
    };
    egui::Area::new(egui::Id::unique("outfit_studio_photo_caption"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .pivot(egui::Align2::CENTER_TOP)
        .fixed_pos(pos2(clear.center().x, clear.top() + GAP))
        .show(ctx, |ui| {
            widgets::overlay(ui, p, egui::Margin::symmetric(12, 7), |ui| {
                ui.set_max_width(width);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (icon, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    paint_glyph(ui, "camera-filled", icon, p.violet_light);
                    ui.label(RichText::new(label).size(12.0).color(p.muted));
                    if !name.is_empty() {
                        ui.label(RichText::new("·").size(12.0).color(p.muted_dim));
                        ui.add(egui::Label::new(RichText::new(name).size(13.5).strong().color(p.ink)).truncate());
                    }
                });
            });
        });
}

/// The controls on glass, beside the square (the column's middle) or over
/// its bottom: in a run, its bar; how to move the camera, why the last
/// photo failed, and the buttons.
fn controls(
    ctx: &egui::Context,
    p: &Palette,
    at: &Layout,
    taking: bool,
    error: &str,
    run: Option<&model::photo_batch::Batch>,
) -> Option<PhotoAction> {
    let (pivot, pos, width, beside) = match at.column {
        Some(column) => (egui::Align2::LEFT_CENTER, column.left_center(), column.width(), true),
        None => (
            egui::Align2::CENTER_BOTTOM,
            pos2(at.clear.center().x, at.clear.bottom() - GAP),
            (at.clear.width() - 2.0 * GAP).min(BAR_MAX),
            false,
        ),
    };
    let inner = (width - 2.0 * f32::from(MARGIN)).max(120.0);
    let mut action = None;
    egui::Area::new(egui::Id::unique("outfit_studio_photo_mode"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .pivot(pivot)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            widgets::overlay(ui, p, egui::Margin::same(MARGIN), |ui| {
                ui.set_width(inner);
                ui.spacing_mut().item_spacing.y = 10.0;
                if let Some(run) = run {
                    run_bar(ui, p, inner, run);
                }
                moves(ui, p, beside);
                if !error.is_empty() {
                    widgets::notice(ui, p, widgets::NoticeKind::Warning, |ui| {
                        ui.add(egui::Label::new(RichText::new(error).size(12.0).color(p.ink)).wrap());
                    });
                }
                action = buttons(ui, p, inner, taking, beside, run.is_some());
            });
        });
    action
}

/// A run's bar: the share of its pieces dealt with, and under it that each
/// photo is taken by itself once the camera rests (`photo_batch::Batch::settled`).
fn run_bar(ui: &mut egui::Ui, p: &Palette, inner: f32, run: &model::photo_batch::Batch) {
    widgets::progress(
        ui,
        p,
        "outfit_studio_photo_run",
        run.progress(),
        inner,
        aurora_i18n::tr!("outfit-studio-photos-auto"),
        None,
    );
}

/// The camera's moves the hints name: an icon, the keys and what they do.
/// The viewer's usual camera (`camera::ToolMode`, LLToolCamera): Alt+click
/// aims at a point, Ctrl+Alt+drag turns around it, the wheel comes closer.
fn camera_moves() -> [(&'static str, &'static str, &'static str); 3] {
    [
        (
            "click-filled",
            aurora_i18n::tr!("outfit-studio-photo-focus-key"),
            aurora_i18n::tr!("outfit-studio-photo-focus"),
        ),
        (
            "rotate-360",
            aurora_i18n::tr!("outfit-studio-photo-orbit-key"),
            aurora_i18n::tr!("outfit-studio-photo-orbit"),
        ),
        (
            "zoom-in-filled",
            aurora_i18n::tr!("outfit-studio-photo-zoom-key"),
            aurora_i18n::tr!("outfit-studio-photo-zoom"),
        ),
    ]
}

/// One hint as the photo viewfinder's key list writes it: the keys in the
/// ink, semibold, `lead` points after what came before, then what they do,
/// muted.
fn append_hint(job: &mut egui::text::LayoutJob, ctx: &egui::Context, p: &Palette, lead: f32, keys: &str, does: &str) {
    let semibold = crate::ui::fonts::semibold(ctx);
    job.append(keys, lead, crate::ui::fonts::semibold_format(&semibold, HINT_SIZE, p.ink));
    job.append(does, 6.0, egui::TextFormat::simple(egui::FontId::proportional(HINT_SIZE), p.muted));
}

/// How to move the camera: a line each beside the square, one wrapped line
/// over it.
fn moves(ui: &mut egui::Ui, p: &Palette, beside: bool) {
    let moves = camera_moves();
    if !beside {
        let mut job = egui::text::LayoutJob::default();
        for (i, (_, keys, does)) in moves.iter().enumerate() {
            let lead = if i > 0 {
                job.append(
                    "·",
                    8.0,
                    egui::TextFormat::simple(egui::FontId::proportional(HINT_SIZE), p.muted_dim),
                );
                8.0
            } else {
                0.0
            };
            append_hint(&mut job, ui.ctx(), p, lead, keys, does);
        }
        ui.add(egui::Label::new(job).wrap());
        return;
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        for (icon, keys, does) in moves {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
                paint_glyph(ui, icon, rect, p.muted);
                let mut job = egui::text::LayoutJob::default();
                append_hint(&mut job, ui.ctx(), p, 0.0, keys, does);
                ui.add(egui::Label::new(job).wrap());
            });
        }
    });
}

/// Take, Frame it again and Cancel, with the keys of the first and the
/// last: Take on top of the column beside the square; in the row over it,
/// Take in the middle like a shutter. In a run (`run`): Take now, Skip and
/// Stop, in the same spots.
fn buttons(ui: &mut egui::Ui, p: &Palette, inner: f32, taking: bool, beside: bool, run: bool) -> Option<PhotoAction> {
    let enter = binding(KeyCode::Enter);
    let escape = binding(KeyCode::Escape);
    let mut action = None;
    if !beside {
        let third = ((inner - 2.0 * BUTTON_GAP) / 3.0).floor();
        let size = Vec2::new(third, TAKE_HEIGHT);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = BUTTON_GAP;
            if let Some(asked) = side_button(ui, p, size, taking, run) {
                action = Some(asked);
            }
            if shutter(ui, p, size, taking, &enter, run) {
                action = Some(PhotoAction::Take);
            }
            if let Some(asked) = end_button(ui, p, size, taking, &escape, run) {
                action = Some(asked);
            }
        });
        return action;
    }
    if shutter(ui, p, Vec2::new(inner, TAKE_HEIGHT), taking, &enter, run) {
        action = Some(PhotoAction::Take);
    }
    if inner >= PAIR_MIN {
        let size = Vec2::new(((inner - BUTTON_GAP) / 2.0).floor(), BUTTON_HEIGHT);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = BUTTON_GAP;
            if let Some(asked) = side_button(ui, p, size, taking, run) {
                action = Some(asked);
            }
            if let Some(asked) = end_button(ui, p, size, taking, &escape, run) {
                action = Some(asked);
            }
        });
    } else {
        let size = Vec2::new(inner, BUTTON_HEIGHT);
        if let Some(asked) = side_button(ui, p, size, taking, run) {
            action = Some(asked);
        }
        if let Some(asked) = end_button(ui, p, size, taking, &escape, run) {
            action = Some(asked);
        }
    }
    action
}

/// Frame it again; in a run, Skip in its place.
fn side_button(ui: &mut egui::Ui, p: &Palette, size: Vec2, taking: bool, run: bool) -> Option<PhotoAction> {
    if !run {
        return reframe_button(ui, p, size, taking).then_some(PhotoAction::Reframe);
    }
    widgets::action_button_if(
        ui,
        p,
        "player-skip-forward-filled",
        aurora_i18n::tr!("outfit-studio-photos-skip"),
        widgets::ActionKind::Flat,
        size,
        !taking,
    )
    .on_hover_text(aurora_i18n::tr!("outfit-studio-photos-skip-tip"))
    .clicked()
    .then_some(PhotoAction::Skip)
}

/// Cancel; in a run, Stop in its place, with the same key.
fn end_button(ui: &mut egui::Ui, p: &Palette, size: Vec2, taking: bool, escape: &Binding, run: bool) -> Option<PhotoAction> {
    if !run {
        return cancel_button(ui, p, size, taking, escape).then_some(PhotoAction::Cancel);
    }
    widgets::action_button_keyed(
        ui,
        p,
        "player-stop-filled",
        aurora_i18n::tr!("outfit-studio-photos-stop"),
        widgets::ActionKind::Flat,
        size,
        !taking,
        Some(escape),
    )
    .on_hover_text(aurora_i18n::tr!("outfit-studio-photos-stop-tip"))
    .clicked()
    .then_some(PhotoAction::Stop)
}

/// A key alone, for the keycaps of a button.
fn binding(code: KeyCode) -> Binding {
    Binding {
        input: Input::key(code),
        ctrl: false,
        shift: false,
        alt: false,
    }
}

/// Take (Take now in a run, whose photos also take themselves), with
/// Enter; while the photo is drawn and saved, a spinner and "Taking the
/// photo…" on its face instead.
fn shutter(ui: &mut egui::Ui, p: &Palette, size: Vec2, taking: bool, enter: &Binding, run: bool) -> bool {
    if !taking {
        let label = if run {
            aurora_i18n::tr!("outfit-studio-photos-take-now")
        } else {
            aurora_i18n::tr!("outfit-studio-photo-take")
        };
        return widgets::action_button_keyed(ui, p, "camera-filled", label, widgets::ActionKind::Primary, size, true, Some(enter))
            .clicked();
    }
    const SPINNER: f32 = 14.0;
    const SPINNER_GAP: f32 = 7.0;
    let face = widgets::action_button_if(ui, p, "", "", widgets::ActionKind::Primary, size, false).rect;
    let label = aurora_i18n::tr!("outfit-studio-photo-taking");
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), egui::FontId::proportional(12.5), p.on_accent);
    let left = face.center().x - (SPINNER + SPINNER_GAP + galley.size().x) / 2.0;
    egui::Spinner::new().color(p.on_accent).paint_at(
        ui,
        Rect::from_center_size(pos2(left + SPINNER / 2.0, face.center().y), Vec2::splat(SPINNER)),
    );
    let origin = widgets::row_text_origin(ui.painter(), &galley, left + SPINNER + SPINNER_GAP, face.center().y);
    ui.painter().galley(origin, galley, p.on_accent);
    false
}

fn reframe_button(ui: &mut egui::Ui, p: &Palette, size: Vec2, taking: bool) -> bool {
    widgets::action_button_if(
        ui,
        p,
        "focus-centered",
        aurora_i18n::tr!("outfit-studio-photo-reframe"),
        widgets::ActionKind::Flat,
        size,
        !taking,
    )
    .clicked()
}

fn cancel_button(ui: &mut egui::Ui, p: &Palette, size: Vec2, taking: bool, escape: &Binding) -> bool {
    widgets::action_button_keyed(
        ui,
        p,
        "x",
        aurora_i18n::tr!("outfit-studio-photo-cancel"),
        widgets::ActionKind::Flat,
        size,
        !taking,
        Some(escape),
    )
    .clicked()
}

/// What a press does in the photo mode: Enter takes, Escape cancels, with
/// no modifier (`ctrl` is the shortcut mask, Command on macOS): Shift+Esc
/// stays the world's.
fn key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<PhotoAction> {
    if ctrl || shift || alt {
        return None;
    }
    match key {
        egui::Key::Enter => Some(PhotoAction::Take),
        egui::Key::Escape => Some(PhotoAction::Cancel),
        _ => None,
    }
}

/// The egui key of a winit press, for the keys the photo mode reads; the
/// keypad's Enter is Enter in egui, and opens the nearby chat as well.
fn egui_key(code: KeyCode) -> Option<egui::Key> {
    match code {
        KeyCode::Enter | KeyCode::NumpadEnter => Some(egui::Key::Enter),
        KeyCode::Escape => Some(egui::Key::Escape),
        _ => None,
    }
}

/// The keys are the photo mode's while no text field has the keyboard (a
/// field types Enter, the nearby chat's sends with it) and no menu is open
/// (Escape closes it first).
fn keyboard_free(ctx: &egui::Context) -> bool {
    !ctx.text_edit_focused() && !egui::Popup::is_any_open(ctx)
}

/// Whether the photo mode takes this press, asked by the app before the
/// world's bindings see it, while the photo mode is up
/// (`app::outfit_studio`). Taken while the photo is drawn too, to do
/// nothing: the camera must not move under it.
pub fn takes_key(ctx: &egui::Context, code: KeyCode, mods: Mods) -> bool {
    egui_key(code)
        .and_then(|key| key_action(key, mods.ctrl, mods.shift, mods.alt))
        .is_some()
        && keyboard_free(ctx)
}

/// Removes this frame's presses of Enter and Escape from egui's input, so
/// that nothing else acts on them, and gives the first one's action; a held
/// key's repeats do nothing.
fn take_keys(ctx: &egui::Context) -> Option<PhotoAction> {
    ctx.input_mut(|i| {
        let mut first = None;
        i.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            let ctrl = modifiers.command || modifiers.ctrl;
            let Some(action) = key_action(*key, ctrl, modifiers.shift, modifiers.alt) else {
                return true;
            };
            if !*repeat && first.is_none() {
                first = Some(action);
            }
            false
        });
        first
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(w: f32, h: f32) -> Rect {
        Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, h))
    }

    /// What Aurora's islands leave: 52 points at the top and the bottom, 8
    /// at the sides.
    fn room(w: f32, h: f32) -> Rect {
        Rect::from_min_max(pos2(8.0, 52.0), pos2(w - 8.0, h - 52.0))
    }

    #[test]
    fn the_square_is_what_the_photo_takes() {
        for (w, h) in [(1170.0, 700.0), (1915.0, 1000.0), (980.0, 560.0)] {
            let at = layout(screen(w, h), room(w, h));
            assert_eq!(at.square.size(), Vec2::splat(h), "the window's height of view");
            assert_eq!(at.square.center(), pos2(w / 2.0, h / 2.0));
            // the caption, and the controls over the square, stay clear of the bars
            assert_eq!(at.clear.top(), 52.0);
            assert_eq!(at.clear.bottom(), h - 52.0);
            assert_eq!(at.clear.width(), h);
        }
        // taller than wide: the width is the side
        let at = layout(screen(700.0, 1000.0), room(700.0, 1000.0));
        assert_eq!(at.square, Rect::from_min_max(pos2(0.0, 150.0), pos2(700.0, 850.0)));
        assert_eq!(at.clear.top(), 150.0, "the square starts below the bars");
        assert_eq!(at.clear.bottom(), 850.0);
    }

    #[test]
    fn the_controls_stand_beside_the_square_when_there_is_room() {
        // 1170 x 700: 235 points on each side of the square
        let column = layout(screen(1170.0, 700.0), room(1170.0, 700.0))
            .column
            .expect("room beside the square");
        assert_eq!(column.left(), 935.0 + GAP);
        assert_eq!(column.width(), 1170.0 - 935.0 - 2.0 * GAP);
        assert_eq!(column.top(), 52.0 + GAP);
        assert_eq!(column.bottom(), 700.0 - 52.0 - GAP);
        assert!(
            column.width() - 2.0 * f32::from(MARGIN) < PAIR_MIN,
            "Frame it again and Cancel stack"
        );
        // maximised at 1915 x 1000: as wide as it gets, the pair on one row
        let wide = layout(screen(1915.0, 1000.0), room(1915.0, 1000.0)).column;
        assert_eq!(wide.map(|c| c.width()), Some(COLUMN_MAX));
        assert!(wide.is_some_and(|c| c.width() - 2.0 * f32::from(MARGIN) >= PAIR_MIN));
        // the least window, 980 x 560: still beside
        assert!(layout(screen(980.0, 560.0), room(980.0, 560.0)).column.is_some());
        // 4:3, and taller than wide: over the square's bottom
        assert_eq!(layout(screen(1024.0, 768.0), room(1024.0, 768.0)).column, None);
        assert_eq!(layout(screen(700.0, 1000.0), room(700.0, 1000.0)).column, None);
    }

    #[test]
    fn enter_takes_and_escape_cancels_with_no_modifier() {
        use egui::Key as K;
        assert_eq!(key_action(K::Enter, false, false, false), Some(PhotoAction::Take));
        assert_eq!(key_action(K::Escape, false, false, false), Some(PhotoAction::Cancel));
        assert_eq!(key_action(K::Enter, false, true, false), None, "Shift+Enter is no shutter");
        assert_eq!(key_action(K::Escape, false, true, false), None, "Shift+Esc stays the world's");
        assert_eq!(key_action(K::Enter, true, false, false), None);
        assert_eq!(key_action(K::Escape, false, false, true), None);
        assert_eq!(key_action(K::Space, false, false, false), None);
        assert_eq!(
            key_action(K::Num1, false, false, false),
            None,
            "the Studio's camera keys are not read here"
        );
    }

    #[test]
    fn the_app_asks_about_the_keys_egui_reads() {
        for code in [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape] {
            let key = egui_key(code).expect("a key of the photo mode");
            assert!(key_action(key, false, false, false).is_some());
        }
        assert_eq!(
            egui_key(KeyCode::NumpadEnter),
            Some(egui::Key::Enter),
            "the keypad's Enter opens the chat too"
        );
        assert_eq!(egui_key(KeyCode::Space), None);
        assert_eq!(egui_key(KeyCode::KeyW), None, "the world keeps its moves");
    }

    #[test]
    fn the_keys_are_the_photo_mode_s_unless_a_text_field_has_the_keyboard() {
        let ctx = egui::Context::default();
        assert!(takes_key(&ctx, KeyCode::Enter, Mods::default()));
        assert!(takes_key(&ctx, KeyCode::NumpadEnter, Mods::default()));
        assert!(takes_key(&ctx, KeyCode::Escape, Mods::default()));
        assert!(
            !takes_key(&ctx, KeyCode::ArrowLeft, Mods::default()),
            "the camera's keys stay the world's"
        );
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        assert!(!takes_key(&ctx, KeyCode::Escape, shift));
        // a button with the keyboard: Enter still takes the photo
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique("a_button")));
        assert!(takes_key(&ctx, KeyCode::Enter, Mods::default()));
        // a text field of another window has the keyboard: Enter is its own
        let field = egui::Id::unique("a_text_field");
        egui::text_edit::TextEditState::default().store(&ctx, field);
        ctx.memory_mut(|m| m.request_focus(field));
        assert!(!takes_key(&ctx, KeyCode::Enter, Mods::default()));
        assert!(!takes_key(&ctx, KeyCode::Escape, Mods::default()));
    }
}
