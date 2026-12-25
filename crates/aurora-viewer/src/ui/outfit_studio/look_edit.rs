//! A saved look edited without wearing it (Outfit Studio, Aurora's own):
//! pieces dropped on the look opened over the wardrobe go in it, a piece
//! of it comes out with the button on its card, and "Add to a look" in a
//! piece's menu does the same from anywhere in the Studio. A look holds
//! links only: the items themselves stay where they are in the inventory.
//! Each change replaces the look's links with its new contents through the
//! outfit action "Update with what I wear" sends (`Action::SaveStaged` with
//! `over`, `appearance::staged_save`), its clothing kept in its layers
//! (`look_model::linked_contents`); a look whose rewrite would lose a link
//! (to a gesture or a folder) is left to the inventory. Nothing changes
//! while an outfit change is on its way, as the app takes none meanwhile.

use super::*;
use crate::world::outfit_studio::looks as look_model;

/// The side of the button that takes a piece out, and its margin from the
/// picture's edges, as the buttons over a look's card.
const BUTTON: f32 = 24.0;
const MARGIN: f32 = 6.0;
/// The hint line over the opened look's pieces.
const HINT_SIZE: f32 = 11.5;
const HINT_ICON: f32 = 14.0;

/// What the opened look's pieces may do this frame, read once for all of
/// them (`open_look`).
pub(super) struct Editing {
    pub(super) folder: Uuid,
    busy: bool,
    /// Why the look cannot change here for as long as it lasts (`standing`).
    reason: Option<&'static str>,
    /// How many of its pieces it links; the others are kept inside its
    /// folder.
    links: usize,
}

impl Editing {
    pub(super) fn of(view: &View, folder: Uuid, items: &[Uuid]) -> Editing {
        let inv = view.inv();
        Editing {
            folder,
            busy: view.busy,
            reason: standing(inv, folder),
            links: items.iter().filter(|id| !look_model::kept_inside(inv, folder, **id)).count(),
        }
    }

    /// Why the look takes no piece in or out now; none when it does.
    fn blocked(&self) -> Option<&'static str> {
        self.reason
            .or_else(|| self.busy.then(|| aurora_i18n::tr!("outfit-studio-look-edit-busy")))
    }

    /// Why `id` cannot come out of the look now: a piece kept inside its
    /// folder is no link, and the last piece leaves nothing to save (a
    /// look with no link is no outfit, `staged_save` refuses it).
    fn removal_blocked(&self, view: &View, id: Uuid) -> Option<&'static str> {
        if let Some(why) = self.blocked() {
            return Some(why);
        }
        if look_model::kept_inside(view.inv(), self.folder, id) {
            return Some(aurora_i18n::tr!("outfit-studio-look-edit-inside"));
        }
        (self.links <= 1).then(|| aurora_i18n::tr!("outfit-studio-look-edit-last"))
    }
}

/// Why the look cannot change here while it lasts: its links are not all
/// read yet (`appearance::complete`, which `staged_save` asks for), or it
/// holds a link a rewrite would lose (`look_model::rewritable`).
fn standing(inv: &Inventory, folder: Uuid) -> Option<&'static str> {
    if !appearance::complete(inv, folder) {
        Some(aurora_i18n::tr!("outfit-studio-look-edit-loading"))
    } else if !look_model::rewritable(inv, folder) {
        Some(aurora_i18n::tr!("outfit-studio-look-edit-kept"))
    } else {
        None
    }
}

/// `standing`, or the outfit change on its way.
fn blocked(view: &View, folder: Uuid) -> Option<&'static str> {
    standing(view.inv(), folder).or_else(|| view.busy.then(|| aurora_i18n::tr!("outfit-studio-look-edit-busy")))
}

/// What letting go of something on a look, or picking the look in a
/// piece's menu, does.
enum Outcome {
    /// The look's new links, the pieces that go in and the body parts they
    /// take the place of.
    Adds(look_model::Added),
    /// Everything offered is in the look already.
    Already(Vec<Uuid>),
    /// Nothing goes in, and why.
    Refused(String),
}

/// What `ids` (items, links or folders, as a drop or a menu offers them)
/// do to the look `folder`.
fn plan(view: &View, folder: Uuid, ids: &[Uuid]) -> Outcome {
    if let Some(why) = blocked(view, folder) {
        return Outcome::Refused(why.to_string());
    }
    let inv = view.inv();
    let offer = look_model::offered(inv, ids);
    if offer.pieces.is_empty() {
        let why = if offer.elsewhere > 0 {
            aurora_i18n::tr!("world-inventory-actions-copy-this-item-to-your-inventory-first")
        } else {
            aurora_i18n::tr!("outfit-studio-msg-not-wearable")
        };
        return Outcome::Refused(why.to_string());
    }
    let contents = look_model::linked_contents(inv, folder);
    let held = studio_inv::outfit_contents(inv, folder);
    let added = look_model::with_pieces(&contents, &held, &offer.pieces, |id| look_model::body_part(inv, id));
    if added.added.is_empty() {
        Outcome::Already(added.already)
    } else {
        Outcome::Adds(added)
    }
}

/// Does what `plan` found, and says it in the line under the board; a
/// piece the look holds already is said quietly, not as an error.
fn apply(view: &View, out: &mut Out, folder: Uuid, outcome: &Outcome) {
    let look = view.name(folder);
    match outcome {
        Outcome::Adds(added) => {
            let names = view.names(&added.added);
            let text = if added.replaced.is_empty() {
                aurora_i18n::tr!("outfit-studio-look-msg-adding", names = names, look = look.clone())
            } else {
                aurora_i18n::tr!(
                    "outfit-studio-look-msg-adding-instead",
                    names = names,
                    old = view.names(&added.replaced),
                    look = look.clone()
                )
            };
            out.message = Some((text, false));
            save(out, folder, look, added.items.clone());
        }
        Outcome::Already(ids) => {
            out.message = Some((
                aurora_i18n::tr!("outfit-studio-look-msg-already", names = view.names(ids), look = look),
                false,
            ));
        }
        Outcome::Refused(why) => out.message = Some((why.clone(), true)),
    }
}

/// The look's links replaced by `items`, as "Update with what I wear"
/// replaces them; nothing is worn or taken off.
fn save(out: &mut Out, folder: Uuid, name: String, items: Vec<Uuid>) {
    out.requests.push(Request::Plain(Action::SaveStaged {
        name,
        items,
        over: Some(folder),
    }));
}

/// `ids` added to the look `folder`, or why not, in the line under the
/// board.
pub(super) fn add(view: &View, out: &mut Out, folder: Uuid, ids: &[Uuid]) {
    apply(view, out, folder, &plan(view, folder, ids));
}

/// The piece `id` taken out of the opened look; the item itself stays in
/// the inventory.
fn take_out(view: &View, out: &mut Out, edit: &Editing, id: Uuid) {
    if let Some(why) = edit.removal_blocked(view, id) {
        out.message = Some((why.to_string(), true));
        return;
    }
    let Some(items) = look_model::without_piece(&look_model::linked_contents(view.inv(), edit.folder), id) else {
        return;
    };
    let look = view.name(edit.folder);
    out.message = Some((
        aurora_i18n::tr!("outfit-studio-look-msg-taking-out", name = view.name(id), look = look.clone()),
        false,
    ));
    save(out, edit.folder, look, items);
}

/// The line over the opened look's pieces: how to change it, or why it
/// cannot be changed here. An outfit change on its way is left out: it
/// passes in a moment, and the line would flicker at every wear.
pub(super) fn hint(ui: &mut egui::Ui, p: &Palette, edit: &Editing) {
    let (icon, text, ink, tint) = match edit.reason {
        Some(why) => ("info-circle-filled", why, p.ink, p.warn),
        None => (
            "drag-drop",
            aurora_i18n::tr!("outfit-studio-look-edit-hint"),
            p.muted,
            p.violet_light,
        ),
    };
    let width = ui.available_width();
    let indent = HINT_ICON + 6.0;
    let galley = ui.painter().layout(
        text.to_owned(),
        egui::FontId::proportional(HINT_SIZE),
        ink,
        (width - indent).max(40.0),
    );
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, galley.size().y.max(HINT_ICON)), Sense::hover());
    paint_glyph(ui, icon, Rect::from_min_size(rect.min, Vec2::splat(HINT_ICON)), tint);
    ui.painter().galley(pos2(rect.left() + indent, rect.top()), galley, ink);
    ui.add_space(6.0);
}

/// The pointer rests on a piece's card and nothing is carried: its button
/// shows, over the corner of the worn mark.
pub(super) fn pointer_on(ui: &egui::Ui, card: Rect) -> bool {
    ui.rect_contains_pointer(card) && !egui::DragAndDrop::has_any_payload(ui.ctx())
}

/// The button over the top right corner of a piece's picture `pic` that
/// takes it out of the look; greyed, its tooltip saying why, when it cannot
/// come out now. No question asked: the item stays in the inventory, and
/// the line under the board says what happened.
pub(super) fn take_out_button(ui: &egui::Ui, p: &Palette, view: &View, out: &mut Out, edit: &Editing, id: Uuid, pic: Rect) {
    let rect = Rect::from_min_size(pos2(pic.right() - MARGIN - BUTTON, pic.top() + MARGIN), Vec2::splat(BUTTON));
    // it takes the drags that start on it too, so the card under it is not
    // hovered meanwhile: no preview of the piece over the button's tooltip
    let resp = ui.interact(
        rect,
        egui::Id::unique(("outfit_studio_look_take_out", edit.folder, id)),
        Sense::click_and_drag(),
    );
    let why = edit.removal_blocked(view, id);
    if why.is_none() {
        super::looks::hover_button(ui, p, rect, "square-minus-filled", resp.hovered());
    } else {
        ui.painter()
            .rect_filled(rect, ui.visuals().widgets.inactive.corner_radius, p.panel.gamma_multiply(0.88));
        paint_glyph(ui, "square-minus-filled", rect.shrink(5.0), p.muted_dim);
    }
    let tip = why.unwrap_or(aurora_i18n::tr!("outfit-studio-look-take-out-tip"));
    if resp.on_hover_text(tip).clicked() && why.is_none() {
        take_out(view, out, edit, id);
    }
}

/// What letting the carried thing go on the opened look does, kept for the
/// next frames of the drag while nothing it reads changes.
#[derive(Clone)]
struct Planned {
    key: (Carried, Uuid, u64, bool),
    outcome: Arc<Outcome>,
}

fn planned_id() -> egui::Id {
    egui::Id::unique("outfit_studio_look_drop")
}

fn planned(ctx: &egui::Context, view: &View, folder: Uuid, what: &Carried) -> Arc<Outcome> {
    let key = (what.clone(), folder, view.inv().generation, view.busy);
    if let Some(found) = ctx.data(|d| d.get_temp::<Planned>(planned_id())).filter(|p| p.key == key) {
        return found.outcome;
    }
    let ids = match what {
        Carried::Item(id) | Carried::Look(id) => vec![*id],
        Carried::Items(ids) => ids.clone(),
    };
    let outcome = Arc::new(plan(view, folder, &ids));
    ctx.data_mut(|d| {
        d.insert_temp(
            planned_id(),
            Planned {
                key,
                outcome: outcome.clone(),
            },
        )
    });
    outcome
}

/// The opened look under a carried card, look, selection, worn piece or
/// inventory items: outlined softly from the first moment of a drag it
/// takes, strongly under the pointer, red with why when it takes none of
/// it, a plain outline when all of it is in the look already; added on
/// release. Painted over `rect`, after what the look shows.
pub(super) fn drop_zone(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, edit: &Editing, rect: Rect) {
    if !egui::DragAndDrop::has_any_payload(ui.ctx()) {
        return;
    }
    let Some(carry) = drag::carried(ui.ctx(), view) else {
        return;
    };
    let outcome = planned(ui.ctx(), view, edit.folder, &carry.what);
    let adds = matches!(*outcome, Outcome::Adds(_));
    if !ui.rect_contains_pointer(rect) {
        if adds {
            drag::paint(ui, p, rect, drag::Strength::Soft, true);
        }
        return;
    }
    let (strength, ok, line) = match &*outcome {
        Outcome::Adds(_) => (
            drag::Strength::Strong,
            true,
            drag::Line {
                text: aurora_i18n::tr!("outfit-studio-look-drop-add", look = view.name(edit.folder)),
                icon: "circle-plus-filled",
                refused: false,
            },
        ),
        Outcome::Already(_) => (
            drag::Strength::Outline,
            true,
            drag::Line {
                text: aurora_i18n::tr!("outfit-studio-look-drop-already").to_string(),
                icon: "check",
                refused: false,
            },
        ),
        Outcome::Refused(why) => (
            drag::Strength::Strong,
            false,
            drag::Line {
                text: why.clone(),
                icon: "ban",
                refused: true,
            },
        ),
    };
    drag::paint(ui, p, rect, strength, ok);
    drag::say(ui.ctx(), Some(line));
    inventory::drag::feedback(
        ui.ctx(),
        if adds {
            egui::CursorIcon::Copy
        } else {
            egui::CursorIcon::NotAllowed
        },
    );
    if let Outcome::Refused(why) = &*outcome {
        drag::refusal_pill(ui, p, rect, why);
    }
    if ui.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(ui.ctx());
        apply(view, out, edit.folder, &outcome);
    }
}

/// "Add to a look" in a piece's menu (`menus::item`): the saved looks by
/// name, those that hold the piece already checked; the one picked takes
/// it in without it being worn (`add`). Greyed, with why, while an outfit
/// change is on its way or there is no look. The looks scroll when they
/// are more than the window holds.
pub(super) fn add_menu(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid) {
    let label = aurora_i18n::tr!("outfit-studio-look-add-to");
    let looks = super::looks(view.inv());
    if view.busy || looks.is_empty() {
        let tip = if view.busy {
            aurora_i18n::tr!("outfit-studio-look-edit-busy")
        } else {
            aurora_i18n::tr!("outfit-studio-no-looks")
        };
        menu::submenu_heading(ui, p, "circle-plus-filled", label, false, |_| {}).on_hover_text(tip);
        return;
    }
    menu::submenu(ui, p, "circle-plus-filled", label, true, |ui| {
        let room = (ui.ctx().content_rect().bottom() - ui.cursor().top() - 12.0).max(120.0);
        crate::ui::scroll_area::ScrollArea::vertical()
            .id_salt("outfit_studio_add_to_look")
            .max_height(room)
            .show(ui, |ui| {
                for (folder, name) in &looks {
                    let holds = look_model::holds(view.inv(), *folder, id);
                    if menu::check(ui, p, "Inv_LookFolderClosed", name, holds, true) {
                        add(view, out, *folder, &[id]);
                    }
                }
            });
    });
}
