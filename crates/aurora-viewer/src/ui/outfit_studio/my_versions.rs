//! The user's own versions in the Outfit Studio's window (Aurora's own; the
//! model is `world::outfit_studio::my_versions`, the app's part
//! `app::studio_versions`): two of the same top in two colours, from one
//! fatpack HUD. "Make my own version" in the menu of a card, or of a piece
//! on the look, asks for a name; the copy is made in the product's own
//! folder and put on in place of the original with the product's HUD, and
//! what is picked there stays on the copy. The card's panel lists the
//! versions under "My versions", each worn by a click, its menu renaming it,
//! giving it a colour dot, a photo or a card of its own, or throwing it
//! away.
//!
//! The dialogs are kept in egui's memory, as the pick panel is (`variants`):
//! a menu, which holds no window state, opens them.

use super::product::{self, Role};
use super::*;
use crate::world::outfit_studio::my_versions::{self as own, Change, DOTS, Home, Made, NameRefusal, Refusal as NoVersion, Task};
use crate::world::outfit_studio::variants::{Group, start, version};
use std::borrow::Cow;

/// "Make my own version".
const ICON: &str = "copy-filled";
const DIALOG_WIDTH: f32 = 360.0;
/// The versions to choose from scroll past this height.
const CHOICES_MAX: f32 = 220.0;
/// Room for the piece's name before a version's own in a folder's name
/// (`own::folder_name`).
const NAME_CHARS: usize = 40;

/// What the window keeps of the versions from frame to frame.
#[derive(Default)]
pub struct Mine {
    /// A version the app has just made, to put on (`app::studio_versions`).
    pub made: Option<Made>,
    /// The same while the cards do not know it yet (`frame::reading`): the
    /// inventory's generation and the data's revision they must be read at.
    waiting: Option<(Made, (u64, u64))>,
    /// What the menus of the pick panel's pills ask, which has no `Out` of
    /// its own at hand: done with the frame's (`run`).
    pub(super) out: Out,
}

impl Mine {
    /// The window closed: a version just made stays off.
    pub(super) fn forget(&mut self) {
        self.made = None;
        self.waiting = None;
    }

    /// The version to put on now: the one just made, once `covers` says that
    /// the cards were read at the generation and the revision it came with,
    /// so that its product's alpha and HUD are known to go with it.
    fn ready(&mut self, now: (u64, u64), covers: impl FnOnce((u64, u64)) -> bool) -> Option<Made> {
        if let Some(made) = self.made.take() {
            self.waiting = Some((made, now));
        }
        let at = self.waiting.as_ref()?.1;
        covers(at).then(|| self.waiting.take())?.map(|(made, _)| made)
    }
}

#[derive(Clone)]
enum Dialog {
    Make(Make),
    Rename { folder: Uuid, name: String },
    Delete { folder: Uuid },
}

/// "Make my own version" while its dialog is open.
#[derive(Clone)]
struct Make {
    /// The piece the dialog was opened on.
    item: Uuid,
    /// The piece to copy; none while the card has several versions and
    /// nothing says which.
    source: Option<Uuid>,
    /// The version chosen in the dialog: a value per row of the card, or the
    /// piece itself on a card without rows.
    picks: Vec<Option<u16>>,
    member: Option<Uuid>,
    name: String,
}

#[derive(Clone)]
struct Open {
    dialog: Dialog,
    /// The frame it was last drawn on: a dialog the window did not draw on
    /// the frame before (closed, another tab) is let go.
    shown: u64,
}

fn dialog_key() -> egui::Id {
    egui::Id::unique("outfit_studio_my_version")
}

fn frame_nr(ctx: &egui::Context) -> u64 {
    ctx.cumulative_frame_nr_for(egui::ViewportId::ROOT)
}

fn open(ctx: &egui::Context, dialog: Dialog) {
    let shown = frame_nr(ctx);
    ctx.data_mut(|d| d.insert_temp(dialog_key(), Open { dialog, shown }));
}

/// A version of the user's as its menu needs it: the folder it lies in, its
/// name, its pieces.
struct Version<'a> {
    folder: Uuid,
    label: &'a str,
    items: &'a [Uuid],
    /// It can have a card of its own beside the product's; a loose piece's
    /// version has one anyway.
    on_card: bool,
}

/// Why a piece has no version of its own, in plain words.
fn refusal(why: NoVersion) -> &'static str {
    match why {
        NoVersion::Nothing => aurora_i18n::tr!("outfit-studio-mine-why-nothing"),
        NoVersion::BodyPart => aurora_i18n::tr!("outfit-studio-mine-why-kind"),
        NoVersion::NoCopy => aurora_i18n::tr!("outfit-studio-mine-why-no-copy"),
        NoVersion::Loading => aurora_i18n::tr!("outfit-studio-mine-why-loading"),
    }
}

fn dot_label(id: &str) -> &'static str {
    match id {
        "black" => aurora_i18n::tr!("outfit-studio-mine-color-black"),
        "gray" => aurora_i18n::tr!("outfit-studio-mine-color-gray"),
        "white" => aurora_i18n::tr!("outfit-studio-mine-color-white"),
        "brown" => aurora_i18n::tr!("outfit-studio-mine-color-brown"),
        "red" => aurora_i18n::tr!("outfit-studio-mine-color-red"),
        "orange" => aurora_i18n::tr!("outfit-studio-mine-color-orange"),
        "yellow" => aurora_i18n::tr!("outfit-studio-mine-color-yellow"),
        "green" => aurora_i18n::tr!("outfit-studio-mine-color-green"),
        "blue" => aurora_i18n::tr!("outfit-studio-mine-color-blue"),
        "purple" => aurora_i18n::tr!("outfit-studio-mine-color-purple"),
        _ => aurora_i18n::tr!("outfit-studio-mine-color-pink"),
    }
}

/// The colour the user gave a version, as it is drawn: content, not theme.
fn dot_color(rgb: [u8; 3]) -> egui::Color32 {
    crate::ui::avatar_marks::color(rgb)
}

/// The versions of the piece `id` on its card: the card itself, or the one
/// of the extra it is ("Hat").
fn card_of(group: &Group, id: Uuid) -> Cow<'_, Group> {
    match product::role(group, id) {
        Some(Role::Extra(at)) => group
            .extras
            .get(at)
            .map_or(Cow::Borrowed(group), |extra| Cow::Owned(product::extra_card(group, extra))),
        _ => Cow::Borrowed(group),
    }
}

/// The name of the piece `id`: its product's, an extra's own.
fn piece_name(view: &View, group: Option<&Group>, id: Uuid) -> String {
    match group {
        Some(group) if !matches!(product::role(group, id), Some(Role::Extra(_))) => group.title.clone().unwrap_or_else(|| view.name(id)),
        _ => view.name(id),
    }
}

/// The piece "Make my own version" on `id` copies: the one worn, whatever
/// version the card shows, else the only one there is; a version of the
/// user's on its own card, that one. `None` when the dialog has to ask.
fn source_of(view: &View, group: Option<&Group>, id: Uuid) -> Option<Uuid> {
    let Some(group) = group else {
        return Some(id);
    };
    if view.worn_set.contains(&id) || matches!(product::role(group, id), Some(Role::Variation(_))) {
        return Some(id);
    }
    if let Some(on) = own::replaced(group, &[id], view.worn_set, |id| view.name_ref(id)).first() {
        return Some(*on);
    }
    (card_of(group, id).members.len() <= 1).then_some(id)
}

/// Opens "Make my own version" on `item`. `picks`: what the pick panel
/// holds, else what a click on the card would start on.
fn open_make(ctx: &egui::Context, view: &View, group: Option<&Group>, item: Uuid, source: Option<Uuid>, picks: Option<&[Option<u16>]>) {
    let picks = match (picks, group) {
        (Some(picks), _) => picks.to_vec(),
        (None, Some(group)) if source.is_none() => {
            let card = card_of(group, item);
            let mut picks = start(view.inv(), view.data, &card, &product::body_now(view)).choice.picks;
            product::settle(&card, &mut picks, None);
            picks
        }
        _ => Vec::new(),
    };
    open(
        ctx,
        Dialog::Make(Make {
            item,
            source,
            picks,
            member: None,
            name: String::new(),
        }),
    );
}

/// "Make my own version" of the card `id`, as its menu opens it (`demo`).
pub(super) fn open_for(ctx: &egui::Context, view: &View, id: Uuid) {
    let groups = variants::groups(view);
    let group = groups.card_of(id);
    open_make(ctx, view, group, id, source_of(view, group, id), None);
}

/// "Make my own version" from the pick panel of `group`, on the version its
/// picks stand for.
pub(super) fn open_from_panel(ctx: &egui::Context, view: &View, group: &Group, picks: &[Option<u16>], current: Option<Uuid>) {
    if let Some(item) = current.or_else(|| group.members.first().copied()) {
        open_make(ctx, view, Some(group), item, current, Some(picks));
    }
}

/// Whether the pieces of a card can have versions of the user's own.
pub(super) fn can_make(view: &View, group: &Group, current: Option<Uuid>) -> bool {
    current
        .or_else(|| group.members.first().copied())
        .is_some_and(|id| own::home(view.inv(), id, group.folder).is_ok())
}

/// The rows of an item's menu for the user's own versions: make one, greyed
/// with the reason where it cannot be; wear one the card has; and on a
/// version itself, what can be done with it. `place`: where the item shows.
pub(super) fn menu_rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, id: Uuid, place: Place, anchor: Rect) {
    let groups = variants::groups(view);
    let group = groups.card_of(id);
    let role = group.and_then(|group| product::role(group, id));
    let aside = !place.on_board() || matches!(role, Some(Role::Hud | Role::Alpha | Role::ExtraHud(_)));
    let source = source_of(view, group, id);
    let why = if aside {
        Some(NoVersion::BodyPart)
    } else {
        own::home(view.inv(), source.unwrap_or(id), group.and_then(|group| group.folder)).err()
    };
    let tip = why.map_or_else(|| aurora_i18n::tr!("outfit-studio-mine-make-tip"), refusal);
    if menu::item_tip(ui, p, ICON, aurora_i18n::tr!("outfit-studio-mine-make"), why.is_none(), tip) {
        open_make(ui.ctx(), view, group, id, source, None);
    }
    if let Some(group) = group.filter(|group| !aside && !group.variations.is_empty()) {
        menu::submenu(ui, p, "stack-2-filled", aurora_i18n::tr!("outfit-studio-mine-title"), true, |ui| {
            let on = |v: &model::variants::Variation| is_on(view, &v.items);
            let original = product::worn(group, view.worn_set) && !group.variations.iter().any(on);
            if menu::check(
                ui,
                p,
                "shirt-filled",
                aurora_i18n::tr!("outfit-studio-card-copy-original"),
                original,
                true,
            ) && !wear_original(view, out, group, None)
            {
                variants::open_for(ui.ctx(), id, anchor);
            }
            for (v, var) in group.variations.iter().enumerate() {
                if menu::check(ui, p, "shirt-filled", &var.label, on(var), true) {
                    wear_version(view, out, group, v, false);
                }
            }
        });
    }
    let loose = group.is_none().then(|| own::version_of(view.inv(), id)).flatten();
    let alone = [id];
    let version = match (group, role) {
        (Some(group), Some(Role::Variation(v))) => group.variations.get(v).map(|var| Version {
            folder: var.folder,
            label: &var.label,
            items: &var.items,
            on_card: true,
        }),
        _ => loose.map(|folder| Version {
            folder,
            label: view.name_ref(folder),
            items: &alone,
            on_card: false,
        }),
    };
    if let Some(version) = version {
        let heading = aurora_i18n::tr!("outfit-studio-mine-this", name = version.label);
        menu::submenu(ui, p, "pencil-filled", &heading, true, |ui| {
            version_rows(ui, p, view, out, &version, false);
        });
    }
    menu::separator(ui, p);
}

fn is_on(view: &View, items: &[Uuid]) -> bool {
    !items.is_empty() && items.iter().all(|id| view.worn_set.contains(id))
}

/// What can be done with a version: its name, its colour dot, its photo
/// (`photo`: the item's own menu has it already), a card of its own, the
/// Trash. True once a dialog opened, which takes the pick panel's place.
fn version_rows(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, version: &Version, photo: bool) -> bool {
    let folder = version.folder;
    let mine = own::manageable(view.inv(), folder);
    let why = if mine {
        ""
    } else {
        aurora_i18n::tr!("outfit-studio-mine-why-folder")
    };
    let mut opened = false;
    if menu::item_tip(ui, p, "pencil-filled", aurora_i18n::tr!("outfit-studio-mine-rename"), mine, why) {
        let name = view.name(folder);
        open(ui.ctx(), Dialog::Rename { folder, name });
        opened = true;
    }
    menu::submenu(ui, p, "palette-filled", aurora_i18n::tr!("outfit-studio-mine-color"), true, |ui| {
        for dot in DOTS {
            if menu::swatch(ui, p, dot_color(dot.rgb), dot_label(dot.id)) {
                out.edits.push(Edit::MyVersion(Change::Color(folder, Some(dot.id))));
            }
        }
        if menu::item(ui, p, "x", aurora_i18n::tr!("outfit-studio-mine-color-none")) {
            out.edits.push(Edit::MyVersion(Change::Color(folder, None)));
        }
    });
    if photo && let Some(first) = version.items.first() {
        let place = view.placed(*first).map_or(Place::Accessories, |at| at.place);
        menus::photo_rows(ui, p, view, out, *first, place);
    }
    if version.on_card {
        let mut alone = view.data.version_alone(folder);
        if menu::toggle(
            ui,
            p,
            "layout-grid-filled",
            aurora_i18n::tr!("outfit-studio-mine-own-card"),
            &mut alone,
        ) {
            out.edits.push(Edit::MyVersion(Change::Alone(folder, alone)));
        }
    }
    menu::separator(ui, p);
    if menu::item_tip(ui, p, "trash-filled", aurora_i18n::tr!("outfit-studio-mine-delete"), mine, why) {
        open(ui.ctx(), Dialog::Delete { folder });
        opened = true;
    }
    opened
}

/// The pill of a version in the pick panel, led by its dot when it has one,
/// `label` its name cut to the panel. A click is the caller's; its menu is
/// here. True with it once a dialog took over.
pub(super) fn pill(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    mine: &mut Mine,
    var: &model::variants::Variation,
    label: &str,
) -> (egui::Response, bool) {
    let lit = is_on(view, &var.items);
    let resp = match view.data.version_rgb(var.folder) {
        Some(rgb) => widgets::dot_pill(ui, p, dot_color(rgb), label, None, lit, false).0,
        None => widgets::filter_pill(ui, p, "", label, lit),
    };
    let resp = resp.on_hover_text(format!(
        "{}\n{}",
        var.label.trim(),
        aurora_i18n::tr!("outfit-studio-card-variation-tip")
    ));
    let version = Version {
        folder: var.folder,
        label: &var.label,
        items: &var.items,
        on_card: true,
    };
    let mut opened = false;
    menu::context_menu(&resp, p, |ui| {
        opened = version_rows(ui, p, view, &mut mine.out, &version, true);
    });
    (resp, opened)
}

/// Wears the user's version `v` of the card, exactly as it is, in place of
/// what is worn of the same piece, as one change.
pub(super) fn wear_version(view: &View, out: &mut Out, group: &Group, v: usize, shift: bool) {
    let Some(var) = group.variations.get(v) else {
        return;
    };
    let label = version_name(view, group, var);
    wear_as(view, out, group, var.items.clone(), label, shift);
}

/// `items` of the card put on in place of what is worn of the same piece,
/// with the alpha that goes with them.
fn wear_as(view: &View, out: &mut Out, group: &Group, items: Vec<Uuid>, label: String, shift: bool) {
    let (items, off) = with_what_goes(view, group, items);
    product::wear(view, out, items, off, label, shift);
}

/// `items` of the card with the alpha that goes with them, and what is worn
/// of the same piece, which comes off.
fn with_what_goes(view: &View, group: &Group, mut items: Vec<Uuid>) -> (Vec<Uuid>, Vec<Uuid>) {
    let name = |id: Uuid| view.name_ref(id);
    let off = own::replaced(group, &items, view.worn_set, name);
    let with = own::goes_with(group, &items, &product::body_now(view), view.worn_set, false, name);
    items.extend(with);
    (items, off)
}

/// What `wear_version` puts on for the version `v` of the card, and takes
/// off, for a change that wears other cards too (`variants::wear_cards`).
pub(super) fn version_pieces(view: &View, group: &Group, v: usize) -> (Vec<Uuid>, Vec<Uuid>) {
    let items = group.variations.get(v).map_or_else(Vec::new, |var| var.items.clone());
    with_what_goes(view, group, items)
}

/// The maker's own in place of the user's version worn: the piece it is a
/// copy of, else `current`, the one the panel's picks stand for. False when
/// neither says which.
pub(super) fn wear_original(view: &View, out: &mut Out, group: &Group, current: Option<Uuid>) -> bool {
    let items = originals(view, group, current);
    if items.is_empty() {
        return false;
    }
    let label = piece_name(view, Some(group), items[0]);
    wear_as(view, out, group, items, label, false);
    true
}

/// The pieces "Original" stands for (`wear_original`).
pub(super) fn originals(view: &View, group: &Group, current: Option<Uuid>) -> Vec<Uuid> {
    let worn: Vec<Uuid> = group
        .variations
        .iter()
        .flat_map(|v| v.items.iter().copied())
        .filter(|id| view.worn_set.contains(id))
        .collect();
    let from = own::originals(group, &worn, |id| view.name_ref(id));
    if !from.is_empty() {
        return from;
    }
    let only = || group.members.first().copied().filter(|_| group.members.len() == 1);
    let picked = current.filter(|id| group.members.contains(id)).or_else(only);
    picked.map(|id| own::with_sides(group, id)).unwrap_or_default()
}

/// "Mira Top - Blue".
fn version_name(view: &View, group: &Group, var: &model::variants::Variation) -> String {
    let piece = match (&group.title, var.items.first()) {
        (Some(title), _) => title.clone(),
        (None, Some(first)) => view.name(*first),
        (None, None) => String::new(),
    };
    own::full_name(&piece, &var.label)
}

/// The version a piece shows on a card of its own ("Show as its own card"),
/// beside the product's.
pub(super) fn own_card(view: &View, group: &Group, id: Uuid) -> Option<usize> {
    if view.data.my_versions.is_empty() {
        return None;
    }
    own_version(view, group, product::role(group, id))
}

/// `own_card` of a piece that is `role` on its card.
pub(super) fn own_version(view: &View, group: &Group, role: Option<Role>) -> Option<usize> {
    match role {
        Some(Role::Variation(v)) => group.variations.get(v).filter(|var| view.data.version_alone(var.folder)).map(|_| v),
        _ => None,
    }
}

/// The name on the card of a version that has one of its own, or that lies
/// beside a loose piece and goes with no product.
pub(super) fn card_name(view: &View, group: Option<&Group>, id: Uuid) -> Option<String> {
    match group {
        Some(group) => {
            let v = own_card(view, group, id)?;
            group.variations.get(v).map(|var| version_name(view, group, var))
        }
        None => {
            let folder = own::version_of(view.inv(), id)?;
            Some(own::full_name(view.name_ref(id), view.name_ref(folder)))
        }
    }
}

/// The versions' part of a frame, once the window is drawn: what the pills'
/// menus asked, the dialog that is open, and a version just made put on.
#[allow(clippy::too_many_arguments)]
pub(super) fn run(ctx: &egui::Context, p: &Palette, world: &World, data: &Data, busy: bool, pics: &Pics, st: &mut State, out: &mut Out) {
    let asked = std::mem::take(&mut st.mine.out);
    out.requests.extend(asked.requests);
    out.edits.extend(asked.edits);
    if asked.message.is_some() {
        out.message = asked.message;
    }
    // the categories' tab reads no outfit: nothing to put on there
    if st.tab == 2 {
        return;
    }
    let outfit = Arc::clone(&st.outfit);
    let view = View::kept(world, data, pics, &outfit, busy);
    dialogs(ctx, p, &view, out);
    let now = (world.inventory.generation, world.outfit_studio.revision());
    let covers = |at| !busy && st.reading.as_ref().is_some_and(|r| r.covers(at));
    if let Some(made) = st.mine.ready(now, covers) {
        wear_made(&view, out, &made);
    }
}

/// Puts a version just made on in place of the original, with the product's
/// HUD to pick its colours in: one change, one Undo.
fn wear_made(view: &View, out: &mut Out, made: &Made) {
    let originals: Vec<Uuid> = made.items.iter().map(|(original, _)| *original).collect();
    let mut items: Vec<Uuid> = made.items.iter().map(|(_, copy)| *copy).collect();
    let name = |id: Uuid| view.name_ref(id);
    let groups = variants::groups(view);
    let group = originals.iter().find_map(|id| groups.card_of(*id));
    let mut off: Vec<Uuid> = originals.iter().copied().filter(|id| view.worn_set.contains(id)).collect();
    let mut hud = false;
    if let Some(group) = group {
        off.extend(
            own::replaced(group, &originals, view.worn_set, name)
                .into_iter()
                .filter(|id| !items.contains(id)),
        );
        items.extend(own::goes_with(
            group,
            &originals,
            &product::body_now(view),
            view.worn_set,
            true,
            name,
        ));
        hud = group
            .huds
            .iter()
            .chain(group.extras.iter().flat_map(|e| &e.huds))
            .any(|h| items.contains(h) || view.worn_set.contains(h));
    }
    let piece = originals.first().map(|id| piece_name(view, group, *id)).unwrap_or_default();
    let label = own::full_name(&piece, &made.name);
    product::wear(view, out, items, off, label, false);
    // a change that was refused says why
    if out.message.as_ref().is_none_or(|(_, warn)| !warn) {
        let text = if hud {
            aurora_i18n::tr!("outfit-studio-mine-made").to_owned()
        } else {
            aurora_i18n::tr!("outfit-studio-mine-made-plain", name = made.name.clone())
        };
        out.message = Some((text, false));
    }
}

/// The dialog that is open: a new version, a new name, or the question
/// before the Trash. It goes away by itself with what it is about.
fn dialogs(ctx: &egui::Context, p: &Palette, view: &View, out: &mut Out) {
    let key = dialog_key();
    let Some(mut open) = ctx.data(|d| d.get_temp::<Open>(key)) else {
        return;
    };
    let now = frame_nr(ctx);
    let there = match &open.dialog {
        Dialog::Make(make) => view.inv().items.contains_key(&make.item),
        Dialog::Rename { folder, .. } | Dialog::Delete { folder } => view.inv().folders.contains_key(folder),
    };
    if !there || now > open.shown + 1 {
        ctx.data_mut(|d| d.remove::<Open>(key));
        return;
    }
    let response = widgets::Modal::new(egui::Id::unique("outfit_studio_my_version_dialog")).show(ctx, |ui| {
        ui.set_width(DIALOG_WIDTH);
        match &mut open.dialog {
            Dialog::Make(make) => make_dialog(ui, p, view, out, make),
            Dialog::Rename { folder, name } => rename_dialog(ui, p, view, out, *folder, name),
            Dialog::Delete { folder } => delete_dialog(ui, p, view, out, *folder),
        }
    });
    if response.inner || response.should_close() {
        ctx.data_mut(|d| d.remove::<Open>(key));
    } else {
        open.shown = now;
        ctx.data_mut(|d| d.insert_temp(key, open));
    }
}

fn title(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(17.0).color(p.ink));
    ui.add_space(8.0);
}

/// The dialogs' last line: what they do, and Cancel. Whether the first was
/// clicked, and whether the dialog closes.
fn buttons(ui: &mut egui::Ui, p: &Palette, icon: &str, label: &str, kind: widgets::ActionKind, enabled: bool) -> (bool, bool) {
    let size = Vec2::new(0.0, 26.0);
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let done = widgets::action_button_if(ui, p, icon, label, kind, size, enabled).clicked() && enabled;
        let cancel = widgets::action_button(ui, p, "x", aurora_i18n::tr!("common-cancel"), widgets::ActionKind::Flat, size).clicked();
        (done, done || cancel)
    })
    .inner
}

fn name_field(ui: &mut egui::Ui, p: &Palette, name: &mut String) {
    ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-mine-name")).color(p.muted));
    widgets::restricted_text_field(ui, true, name, widgets::TextPolicy::PrintableNoPipe, |b, _| {
        egui::TextEdit::singleline(b)
            .char_limit(NAME_CHARS)
            .hint_text(aurora_i18n::tr!("outfit-studio-mine-name-hint"))
            .desired_width(f32::INFINITY)
    });
}

/// Why the dialog cannot go on, under its field.
fn problem(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.add_space(4.0);
    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(p.warn)).wrap());
}

fn make_dialog(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, make: &mut Make) -> bool {
    let groups = variants::groups(view);
    let group = groups.card_of(make.item);
    title(ui, p, aurora_i18n::tr!("outfit-studio-mine-make"));
    let piece = piece_name(view, group, make.item);
    let has_hud = group.is_some_and(|g| !g.huds.is_empty() || g.extras.iter().any(|e| !e.huds.is_empty()));
    let text = if has_hud {
        aurora_i18n::tr!("outfit-studio-mine-make-body", name = piece)
    } else {
        aurora_i18n::tr!("outfit-studio-mine-make-body-plain", name = piece)
    };
    ui.add(egui::Label::new(RichText::new(text).color(p.ink)).wrap());
    ui.add_space(10.0);
    let source = match (make.source, group) {
        (Some(source), _) => Some(source),
        (None, Some(group)) => {
            let card = card_of(group, make.item);
            choose(ui, p, view, &card, make)
        }
        (None, None) => Some(make.item),
    };
    name_field(ui, p, &mut make.name);
    let home = own::home(view.inv(), source.unwrap_or(make.item), group.and_then(|group| group.folder));
    let free = home.as_ref().map(|home| own::name_free(view.inv(), home, &make.name));
    match &free {
        Err(why) => problem(ui, p, refusal(**why)),
        Ok(Err(NameRefusal::Taken)) => problem(ui, p, aurora_i18n::tr!("outfit-studio-mine-name-taken")),
        Ok(_) => {}
    }
    let ready = source.is_some() && matches!(free, Ok(Ok(())));
    let label = aurora_i18n::tr!("outfit-studio-mine-make-do");
    let (done, close) = buttons(ui, p, ICON, label, widgets::ActionKind::Primary, ready);
    if done && let (Some(source), Ok(home)) = (source, home) {
        ask_make(out, group, source, home, &make.name);
    }
    close
}

/// The copy asked of the app: the piece, with the other side of its pair.
fn ask_make(out: &mut Out, group: Option<&Group>, source: Uuid, home: Home, name: &str) {
    out.requests.push(Request::MyVersion(Task::Make {
        home,
        name: name.trim().to_owned(),
        items: group.map_or_else(|| vec![source], |group| own::with_sides(group, source)),
    }));
}

/// The version to copy, chosen in the dialog as in the pick panel: a value
/// per row, or one of the names where no rows tell the versions apart.
fn choose(ui: &mut egui::Ui, p: &Palette, view: &View, card: &Group, make: &mut Make) -> Option<Uuid> {
    ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-mine-which")).color(p.muted));
    ui.add_space(2.0);
    make.picks.resize(card.rows.len(), None);
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_my_version_choices")
        .max_height(CHOICES_MAX)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if !card.rows.is_empty() {
                product::rows(ui, p, card, &mut make.picks, "my_version");
                return;
            }
            let names: Vec<&str> = card.members.iter().map(|m| view.name_ref(*m)).collect();
            let short = product::distinct(&names);
            ui.horizontal_wrapped(|ui| {
                for (k, member) in card.members.iter().enumerate() {
                    let lit = make.member == Some(*member);
                    let label = product::pill_label(ui, "", &short[k]);
                    if widgets::filter_pill(ui, p, "", &label, lit).on_hover_text(names[k]).clicked() {
                        make.member = Some(*member);
                    }
                }
            });
        });
    ui.add_space(8.0);
    if card.rows.is_empty() {
        make.member.filter(|m| card.members.contains(m))
    } else {
        version(card, &make.picks)
    }
}

fn rename_dialog(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, folder: Uuid, name: &mut String) -> bool {
    title(ui, p, aurora_i18n::tr!("outfit-studio-mine-rename-title"));
    name_field(ui, p, name);
    let free = own::rename_free(view.inv(), folder, name);
    if free == Err(NameRefusal::Taken) {
        problem(ui, p, aurora_i18n::tr!("outfit-studio-mine-name-taken"));
    }
    let new = name.trim();
    let ready = free.is_ok() && new != view.name_ref(folder);
    let label = aurora_i18n::tr!("outfit-studio-look-rename-do");
    let (done, close) = buttons(ui, p, "pencil-filled", label, widgets::ActionKind::Primary, ready);
    if done {
        out.requests.push(Request::MyVersion(Task::Rename {
            folder,
            name: new.to_owned(),
        }));
    }
    close
}

/// The question before a version goes to the Trash: its folder's name, and
/// what lies in it. A version that is worn comes off first, its card with it.
fn delete_dialog(ui: &mut egui::Ui, p: &Palette, view: &View, out: &mut Out, folder: Uuid) -> bool {
    title(ui, p, aurora_i18n::tr!("outfit-studio-mine-delete-title"));
    let items = own::contents(view.inv(), folder);
    let on = items.iter().copied().find(|id| view.worn_set.contains(id));
    let text = aurora_i18n::tr!(
        "outfit-studio-mine-delete-ask",
        name = view.name_ref(folder),
        items = view.names(&items)
    );
    ui.add(egui::Label::new(RichText::new(text).color(p.ink)).wrap());
    if on.is_some() {
        ui.add_space(4.0);
        ui.label(RichText::new(aurora_i18n::tr!("outfit-studio-mine-delete-worn")).color(p.ink));
    }
    let label = aurora_i18n::tr!("outfit-studio-mine-delete-do");
    let (done, close) = buttons(ui, p, "trash-filled", label, widgets::ActionKind::Danger, true);
    if done {
        if let Some(on) = on {
            act(view, out, Carried::Item(on), None, false);
        }
        out.requests.push(Request::MyVersion(Task::Delete { folder }));
    }
    close
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_just_made_waits_for_cards_that_know_it() {
        let made = Made {
            folder: Uuid::from_u128(1),
            name: "Blue".into(),
            items: vec![(Uuid::from_u128(2), Uuid::from_u128(3))],
        };
        let mut mine = Mine {
            made: Some(made.clone()),
            ..Default::default()
        };
        assert_eq!(mine.ready((7, 2), |_| false), None, "the cards were read before the copies came");
        // the inventory goes on changing: what it came with still counts
        assert_eq!(mine.ready((9, 4), |at| at != (7, 2)), None);
        assert_eq!(mine.ready((9, 4), |at| at == (7, 2)), Some(made.clone()));
        assert_eq!(mine.ready((9, 4), |_| true), None, "put on once");
        mine.made = Some(made);
        assert_eq!(mine.ready((9, 4), |_| false), None);
        mine.forget();
        assert_eq!(mine.ready((9, 4), |_| true), None, "the window was closed meanwhile");
    }
}
