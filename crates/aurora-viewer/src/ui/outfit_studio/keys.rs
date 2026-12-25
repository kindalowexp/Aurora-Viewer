//! The Outfit Studio's keyboard shortcuts: Ctrl+Z undoes the last change
//! (the top bar's Undo), Ctrl+Y or Ctrl+Shift+Z does it again (its Redo),
//! Delete or Backspace takes off the worn piece under the pointer, Escape
//! closes an opened place (or the first-run help), Ctrl+F goes to the
//! wardrobe's search, and 1, 2 and 3 turn the camera to the front, the side
//! and the back. Aurora's own, like the window.
//!
//! They are the window's while the pointer is over it with the keyboard in
//! no control, or while the keyboard is in one of its controls, and never
//! while a text field has the keyboard, a menu is open or a card is being
//! dragged: what a field types stays the field's, and the keys of the world
//! stay the world's everywhere else. A press reaches the app's own key
//! handling before the window's next frame reads it through egui, so the
//! window says on each frame which keys it would take ([`Claim`]) and the
//! app asks before the world's bindings, the gestures and the nearby chat
//! see the press ([`takes_key`]): Escape over an opened place does not also
//! reset the camera, 1 does not also start the chat. Ctrl+F goes through
//! `find_shortcut`, which settles it with the viewer's Search the same way.
//!
//! Every tip and legend of the Studio names its keys the way the viewer's
//! shortcut lists do (`Binding::label`: "Ctrl+Z", "Delete", "Esc", "⌘Z" on
//! a Mac, translated), and the legends draw them as the same keycaps
//! (`widgets::keycap`).

use super::*;
use crate::keybinds::{Binding, Input, Mods};
use crate::ui::widgets::keycap::{self, Keycap};

/// Height of a line of a key legend.
const LINE: f32 = 20.0;
/// Room between an entry's keys and what they do.
const AFTER: f32 = 6.0;
/// Room between two entries of the first-run help's line of keys.
const BETWEEN: f32 = 14.0;
/// Size of a legend's words.
const FONT: f32 = 11.5;

/// What a key does in the Studio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Undo,
    TakeOff,
    Close,
    Camera(CameraView),
    Redo,
}

impl Command {
    /// The key shown for it (Backspace takes off too, Ctrl+Shift+Z does
    /// again too).
    fn binding(self) -> Binding {
        match self {
            Command::Undo => shown("Z", true, false),
            Command::Redo => shown("Y", true, false),
            Command::TakeOff => shown("Delete", false, false),
            Command::Close => shown("Escape", false, false),
            Command::Camera(CameraView::Front) => shown("1", false, false),
            Command::Camera(CameraView::Side) => shown("2", false, false),
            Command::Camera(CameraView::Back) => shown("3", false, false),
        }
    }
}

/// A binding made only to be shown, `key` named as the user reads it on
/// the keyboard: Undo's letter is the one typed wherever the layout puts
/// it (the press is read by its letter), the camera's keys by the digits of
/// the number row (read by their place), so `Binding::label` and the
/// keycaps write them as they are; Delete and Escape by their codes, which
/// those translate ("Suppr", "Échap").
fn shown(key: &str, ctrl: bool, shift: bool) -> Binding {
    Binding {
        input: Input::Key(key.to_owned()),
        ctrl,
        shift,
        alt: false,
    }
}

/// The command of a press. `ctrl` is the shortcut mask: Control, or
/// Command on macOS, as the viewer's other shortcuts read it
/// (`keybinds::control_down`). The modifiers must be exactly these.
fn command(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<Command> {
    if (key, ctrl, shift, alt) == (egui::Key::Z, true, true, false) {
        return Some(Command::Redo);
    }
    if shift || alt {
        return None;
    }
    match (key, ctrl) {
        (egui::Key::Z, true) => Some(Command::Undo),
        (egui::Key::Y, true) => Some(Command::Redo),
        (egui::Key::Delete | egui::Key::Backspace, false) => Some(Command::TakeOff),
        (egui::Key::Escape, false) => Some(Command::Close),
        (egui::Key::Num1, false) => Some(Command::Camera(CameraView::Front)),
        (egui::Key::Num2, false) => Some(Command::Camera(CameraView::Side)),
        (egui::Key::Num3, false) => Some(Command::Camera(CameraView::Back)),
        _ => None,
    }
}

/// The key of an egui press: the number row by its place, as the viewer's
/// shortcuts read it (`keybinds::native_shortcut_key`), so that 1 to 3 work
/// on a layout whose row types other characters (AZERTY's & é ").
fn pressed_key(key: egui::Key, physical: Option<egui::Key>) -> egui::Key {
    match physical {
        Some(digit @ (egui::Key::Num1 | egui::Key::Num2 | egui::Key::Num3)) => digit,
        _ => key,
    }
}

/// "Undo (Ctrl+Z)": a tooltip with the key of its shortcut, named as the
/// viewer's shortcut lists name it ("Take off (Delete)", "⌘Z" on a Mac).
pub(super) fn tip(_ctx: &egui::Context, text: &str, command: Command) -> String {
    format!("{text} ({})", command.binding().label())
}

/// What an entry of a key legend presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Keys {
    /// The key of a command.
    Of(Command),
    /// 1, 2 and 3: the camera's views.
    Cameras,
    /// Ctrl+F: the wardrobe's search (`find_shortcut`).
    Find,
    /// The shortcut modifier held over a click: Ctrl, or ⌘ on a Mac, as
    /// `Selection::click` reads it (`Modifiers::command`).
    CommandClick,
    /// Shift held over a click.
    ShiftClick,
    /// The right button: the menus.
    RightClick,
}

/// The keycaps of an entry and the words after them ("+ click"), laid out.
struct Pressed {
    caps: Vec<Keycap>,
    after: Option<Arc<egui::Galley>>,
}

impl Pressed {
    /// `behind` is the colour under the caps: a key's name is cut out in it.
    fn new(ui: &egui::Ui, p: &Palette, keys: Keys, behind: egui::Color32) -> Pressed {
        let of = |b: &Binding| keycap::caps(ui, b, behind);
        // the first cap of a modified key is its modifier alone
        let modifier = |ctrl: bool| {
            let mut caps = of(&shown("Z", ctrl, !ctrl));
            caps.truncate(1);
            caps
        };
        let click = aurora_i18n::tr!("outfit-studio-key-click");
        let (caps, after) = match keys {
            Keys::Of(command) => (of(&command.binding()), ""),
            Keys::Cameras => (
                [CameraView::Front, CameraView::Side, CameraView::Back]
                    .into_iter()
                    .flat_map(|camera| of(&Command::Camera(camera).binding()))
                    .collect(),
                "",
            ),
            Keys::Find => (of(&shown("F", true, false)), ""),
            Keys::CommandClick => (modifier(true), click),
            Keys::ShiftClick => (modifier(false), click),
            Keys::RightClick => (
                icons::global("mouse-filled")
                    .map(|texture| Keycap::Icon(texture, keycap::HEIGHT))
                    .into_iter()
                    .collect(),
                "",
            ),
        };
        let after = (!after.is_empty()).then(|| {
            ui.painter()
                .layout_no_wrap(after.to_owned(), egui::FontId::proportional(FONT), p.muted)
        });
        Pressed { caps, after }
    }

    fn width(&self) -> f32 {
        keycap::row_width(&self.caps) + self.after.as_ref().map_or(0.0, |g| keycap::GAP + g.size().x)
    }

    /// Draws the caps from `left_center`, then the words after them.
    fn paint(&self, ui: &egui::Ui, p: &Palette, left_center: egui::Pos2, behind: egui::Color32) {
        keycap::paint_row(ui, p, &self.caps, left_center, behind);
        if let Some(after) = &self.after {
            let left = left_center.x + keycap::row_width(&self.caps) + keycap::GAP;
            widgets::paint_row_text(ui.painter(), after.clone(), left, left_center.y, p.muted);
        }
    }
}

/// Lines of keys one under the other, for a tooltip: the keys in a column,
/// what they do lined up after the widest, as `keycap::legend` draws the
/// viewer's other legends.
pub(super) fn rows(ui: &mut egui::Ui, p: &Palette, lines: &[(Keys, &str)]) {
    // a tooltip's face is the panel's, as `keycap::legend` has it
    let behind = p.panel;
    let laid: Vec<(Pressed, Arc<egui::Galley>)> = lines
        .iter()
        .map(|(keys, text)| {
            let galley = ui
                .painter()
                .layout_no_wrap((*text).to_owned(), egui::FontId::proportional(FONT), p.ink);
            (Pressed::new(ui, p, *keys, behind), galley)
        })
        .collect();
    let column = laid.iter().map(|(keys, _)| keys.width()).fold(0.0, f32::max);
    ui.spacing_mut().item_spacing.y = 0.0;
    for (keys, text) in laid {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(column + AFTER + text.size().x, LINE), Sense::hover());
        keys.paint(ui, p, rect.left_center(), behind);
        widgets::paint_row_text(ui.painter(), text, rect.left() + column + AFTER, rect.center().y, p.ink);
    }
}

/// The Studio's keys in a line that wraps between its entries, each one
/// its keycaps and what it does, the right button last: the first-run
/// help's last line. `behind` is the colour under the caps.
pub(super) fn strip(ui: &mut egui::Ui, p: &Palette, behind: egui::Color32) {
    let entries = [
        (Keys::Of(Command::Undo), aurora_i18n::tr!("outfit-studio-undo")),
        (Keys::Of(Command::TakeOff), aurora_i18n::tr!("outfit-studio-take-off")),
        (Keys::Of(Command::Close), aurora_i18n::tr!("outfit-studio-key-close")),
        (Keys::Find, aurora_i18n::tr!("outfit-studio-key-search")),
        (Keys::Cameras, aurora_i18n::tr!("outfit-studio-key-camera")),
        (Keys::RightClick, aurora_i18n::tr!("outfit-studio-intro-more")),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(BETWEEN, 4.0);
        // each entry one block, so that a line breaks only between entries
        for (keys, text) in entries {
            let pressed = Pressed::new(ui, p, keys, behind);
            let galley = ui
                .painter()
                .layout_no_wrap(text.to_owned(), egui::FontId::proportional(FONT), p.muted);
            let keys_width = pressed.width();
            let (rect, _) = ui.allocate_exact_size(Vec2::new(keys_width + AFTER + galley.size().x, LINE), Sense::hover());
            pressed.paint(ui, p, rect.left_center(), behind);
            widgets::paint_row_text(ui.painter(), galley, rect.left() + keys_width + AFTER, rect.center().y, p.muted);
        }
    });
}

/// The keys the window takes, as it said on the last frame it was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Claim {
    layer: egui::LayerId,
    /// A change to undo, and no wear on its way (the Undo button's state).
    undo: bool,
    /// The same for Redo.
    redo: bool,
    /// The pointer is on a worn piece that can come off.
    take_off: bool,
    /// A place or a side section is opened over the look, or the first-run
    /// help shows.
    close: bool,
    frame: u64,
}

impl Claim {
    fn takes(&self, command: Command) -> bool {
        match command {
            Command::Undo => self.undo,
            Command::Redo => self.redo,
            Command::TakeOff => self.take_off,
            Command::Close => self.close,
            Command::Camera(_) => true,
        }
    }
}

/// Where the keyboard is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keyboard {
    /// In no control.
    Nowhere,
    /// In a control of the window that is not a text field.
    Window,
    /// In a control of another window.
    Elsewhere,
    /// In a text field, the window's own included.
    TextField,
}

/// The rule: the keyboard in the window, or nowhere with the pointer over
/// the window; never while a menu is open or a card is carried (`held`).
fn active(keyboard: Keyboard, pointer_over: bool, held: bool) -> bool {
    !held
        && match keyboard {
            Keyboard::Window => true,
            Keyboard::Nowhere => pointer_over,
            Keyboard::Elsewhere | Keyboard::TextField => false,
        }
}

fn keyboard(ctx: &egui::Context, layer: egui::LayerId) -> Keyboard {
    if ctx.text_edit_focused() {
        return Keyboard::TextField;
    }
    let focused = ctx.memory(|m| m.focused());
    match focused {
        None => Keyboard::Nowhere,
        Some(id) if ctx.read_response(id).is_some_and(|r| r.layer_id == layer) => Keyboard::Window,
        Some(_) => Keyboard::Elsewhere,
    }
}

/// The rule on egui's state now: asked the same way by the window while it
/// is drawn and by the app between two frames.
pub(super) fn active_in(ctx: &egui::Context, layer: egui::LayerId) -> bool {
    let pointer_over = ctx.pointer_latest_pos().and_then(|pos| ctx.layer_id_at(pos)) == Some(layer);
    let held = egui::Popup::is_any_open(ctx) || egui::DragAndDrop::has_any_payload(ctx);
    active(keyboard(ctx, layer), pointer_over, held)
}

fn claim_id() -> egui::Id {
    egui::Id::unique("outfit_studio_keys")
}

fn frame_nr(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT)
}

/// Whether the window takes this press, asked by the app before the
/// world's bindings, the gestures and the nearby chat see it: the window
/// reads the same press through egui on its next frame. `code` and
/// `logical` are winit's, `mods` the viewer's shortcut mask.
pub fn takes_key(ctx: &egui::Context, logical: &winit::keyboard::Key, code: winit::keyboard::KeyCode, mods: Mods) -> bool {
    // the open inbox's digits, arrows, Space and Escape (`inbox`)
    if super::inbox::takes_key(ctx, code, mods) {
        return true;
    }
    let key = match code {
        // (not one of the editing accelerators `native_shortcut_key` knows)
        winit::keyboard::KeyCode::Backspace => Some(egui::Key::Backspace),
        _ => crate::keybinds::native_shortcut_key(logical, code),
    };
    let Some(command) = key.and_then(|key| command(key, mods.ctrl, mods.shift, mods.alt)) else {
        return false;
    };
    let Some(claim) = ctx.data(|d| d.get_temp::<Claim>(claim_id())) else {
        return false;
    };
    claim.frame + 1 >= frame_nr(ctx) && claim.takes(command) && active_in(ctx, claim.layer)
}

/// Takes the window's keys of this frame and does what the first press
/// asks; says which keys it takes for the app's next presses. Called once
/// the window is drawn, when the piece under the pointer is known
/// (`State::hovered_thumb`, set by `board_thumb`).
pub(super) fn run(ui: &egui::Ui, view: &View, st: &mut State, out: &mut Out) {
    let ctx = ui.ctx();
    let thumb = st.hovered_thumb.take();
    let intro = intro::showing(view.data, st);
    let steps = history::here(view, st);
    let claim = Claim {
        layer: ui.layer_id(),
        undo: steps.undo.is_some() && !view.changing,
        redo: steps.redo.is_some() && !view.changing,
        take_off: thumb.is_some(),
        close: st.open_place.is_some() || st.side.big.is_some() || intro,
        frame: frame_nr(ctx),
    };
    ctx.data_mut(|d| d.insert_temp(claim_id(), claim));
    if !active_in(ctx, claim.layer) {
        return;
    }
    let Some(command) = take(ctx, &claim) else {
        return;
    };
    match command {
        Command::Undo => {
            if let Some(step) = steps.undo {
                back_to(view, out, step);
            }
        }
        Command::Redo => {
            if let Some(step) = steps.redo {
                back_to(view, out, step);
            }
        }
        Command::TakeOff => {
            if let Some(id) = thumb {
                act(view, out, Carried::Item(id), None, false);
            }
        }
        Command::Close if intro => intro::dismiss(view.data, st, out),
        Command::Close => st.open_place = None,
        Command::Camera(camera) => out.requests.push(Request::Camera(camera)),
    }
}

/// Removes this frame's presses of the keys the window takes from egui's
/// input, so that no other widget acts on them too, and gives the first
/// one's command. A held key's repeats are taken and do nothing: one press,
/// one change.
fn take(ctx: &egui::Context, claim: &Claim) -> Option<Command> {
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
            let ctrl = modifiers.command || modifiers.ctrl;
            let Some(command) = command(pressed_key(*key, *physical_key), ctrl, modifiers.shift, modifiers.alt) else {
                return true;
            };
            if !claim.takes(command) {
                return true;
            }
            if !*repeat && first.is_none() {
                first = Some(command);
            }
            false
        });
        first
    })
}

/// The wardrobe's search field takes Ctrl+F (`find_shortcut`), which shows
/// in it while it is empty and has not the keyboard, as in the inventory.
pub(super) fn find(ui: &egui::Ui, p: &Palette, field: &egui::Response, empty: bool) {
    if crate::ui::find_shortcut::take(ui, &[field.id]) {
        field.request_focus();
    }
    if empty && !field.has_focus() {
        let caps = widgets::keycap::find_caps(ui, p);
        let left = field.rect.right() - 8.0 - widgets::keycap::row_width(&caps);
        widgets::keycap::paint_row(ui, p, &caps, pos2(left, field.rect.center().y), p.field);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_does_one_thing_with_exactly_its_modifiers() {
        use egui::Key as K;
        assert_eq!(command(K::Z, true, false, false), Some(Command::Undo));
        assert_eq!(command(K::Z, false, false, false), None, "Z alone types");
        assert_eq!(command(K::Z, true, true, false), Some(Command::Redo));
        assert_eq!(command(K::Y, true, false, false), Some(Command::Redo));
        assert_eq!(command(K::Y, true, true, false), None);
        assert_eq!(command(K::Y, false, false, false), None, "Y alone types");
        assert_eq!(command(K::Z, true, true, true), None);
        assert_eq!(command(K::Z, false, true, false), None);
        assert_eq!(command(K::Delete, false, false, false), Some(Command::TakeOff));
        assert_eq!(command(K::Backspace, false, false, false), Some(Command::TakeOff));
        assert_eq!(command(K::Delete, true, false, false), None);
        assert_eq!(command(K::Escape, false, false, false), Some(Command::Close));
        assert_eq!(command(K::Escape, false, true, false), None, "Shift+Esc is the world's");
        assert_eq!(command(K::Num1, false, false, false), Some(Command::Camera(CameraView::Front)));
        assert_eq!(command(K::Num2, false, false, false), Some(Command::Camera(CameraView::Side)));
        assert_eq!(command(K::Num3, false, false, false), Some(Command::Camera(CameraView::Back)));
        assert_eq!(command(K::Num1, true, false, false), None, "Ctrl+1 stays the viewer's");
        assert_eq!(command(K::Num4, false, false, false), None);
        assert_eq!(command(K::F, true, false, false), None, "Ctrl+F goes through find_shortcut");
    }

    #[test]
    fn the_key_a_tooltip_shows_is_the_one_that_works() {
        for c in [
            Command::Undo,
            Command::Redo,
            Command::TakeOff,
            Command::Close,
            Command::Camera(CameraView::Front),
            Command::Camera(CameraView::Side),
            Command::Camera(CameraView::Back),
        ] {
            let b = c.binding();
            let Input::Key(name) = &b.input else {
                panic!("{c:?} shows a mouse button");
            };
            let key = egui::Key::from_name(name).expect("a key egui knows");
            assert_eq!(command(key, b.ctrl, b.shift, b.alt), Some(c), "{name}");
        }
    }

    #[test]
    fn the_number_row_is_read_by_its_place() {
        use egui::Key as K;
        // AZERTY's 1 key types "&", which egui has no key for: its place
        assert_eq!(pressed_key(K::Num1, Some(K::Num1)), K::Num1);
        assert_eq!(pressed_key(K::Quote, Some(K::Num3)), K::Num3);
        assert_eq!(pressed_key(K::Z, Some(K::W)), K::Z, "letters by what they type");
        assert_eq!(pressed_key(K::Escape, None), K::Escape);
    }

    #[test]
    fn the_window_takes_only_what_it_can_do_now() {
        let claim = Claim {
            layer: egui::LayerId::new(egui::Order::Middle, egui::Id::unique(WINDOW)),
            undo: false,
            redo: true,
            take_off: true,
            close: false,
            frame: 0,
        };
        assert!(!claim.takes(Command::Undo), "nothing to undo: Ctrl+Z stays the world's");
        assert!(claim.takes(Command::Redo));
        assert!(claim.takes(Command::TakeOff));
        assert!(!claim.takes(Command::Close), "no opened place: Escape still resets the camera");
        assert!(claim.takes(Command::Camera(CameraView::Side)));
    }

    #[test]
    fn the_keys_are_the_window_s_only_while_the_keyboard_is_free() {
        // the pointer over the window and the keyboard nowhere: its keys
        assert!(active(Keyboard::Nowhere, true, false));
        // the pointer elsewhere: the world's
        assert!(!active(Keyboard::Nowhere, false, false));
        // a control of the window has the keyboard: its keys, wherever the pointer is
        assert!(active(Keyboard::Window, false, false));
        // a text field types them, even the window's own search
        assert!(!active(Keyboard::TextField, true, false));
        // another window's control keeps them
        assert!(!active(Keyboard::Elsewhere, true, false));
        // an open menu or a card being dragged keeps Escape and the rest
        assert!(!active(Keyboard::Nowhere, true, true));
        assert!(!active(Keyboard::Window, true, true));
    }
}
