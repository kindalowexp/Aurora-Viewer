//! A product card's pick panel and what wearing a card puts on (Outfit
//! Studio, Aurora's own; the cards are found by
//! `world::outfit_studio::variants`, laid out in the wardrobe by
//! `variants`). A card stands for one product: its versions, the extras
//! that go on with it (bangs, a hat, a crown), its HUDs and its alpha, the
//! user's own copies of its pieces. The panel shows one row of buttons per
//! choice the versions differ by (the body, a size, the maker's other
//! labels), only the values that lead to a version clickable; or, for
//! versions no rows tell apart, today's grid of pictures. Under them: an
//! on/off switch per extra with its own rows, the HUDs to pick from, the
//! user's own copies ("My versions"), the copies of a version unpacked
//! twice, and Wear. Whatever the panel or a click puts on goes on as ONE
//! change through the board's planner (`drag::plan`, as a drop): one entry
//! in the history, one Undo, Always add and the place locks honoured.
//! What the card puts on is the model's (`variants::wear_items`), never
//! worked out here.

use super::*;
use crate::world::outfit_studio::beside::huds_on;
use crate::world::outfit_studio::copies;
pub(super) use crate::world::outfit_studio::roles::{Role, Slot, role, slot};
use crate::world::outfit_studio::variants::{Body, Choice, Extra, Fit, Group, Row, RowKind, Start, available, version, wear_items};

/// The panel's width with rows of choices: room for a label and a row of
/// sizes side by side.
const PANEL_WIDTH: f32 = 360.0;
/// The least width of a panel that lists its versions in a grid.
const PANEL_MIN: f32 = 280.0;
/// The column of a row's name.
const LABEL_WIDTH: f32 = 78.0;
/// The side of a version's picture in the grid.
const CELL: f32 = 84.0;
const CELL_GAP: f32 = 8.0;
/// Versions side by side before the grid starts another row.
const PER_ROW: usize = 5;
const NAME_SIZE: f32 = 11.5;
const BODIES_SIZE: f32 = 10.5;
/// The rows a version's name takes at most in the grid: what the versions
/// share is left out (`distinct`), so what tells them apart shows whole.
const NAME_ROWS: usize = 3;
/// A pill's label is cut past this many characters, or where the panel's
/// width ends, the whole name in its tooltip.
const PILL_CHARS: usize = 34;
/// The height of a line of a row's values.
const LINE_HEIGHT: f32 = 26.0;
/// What a name's leftover start may begin with once the words the names
/// share are left out ("- S", "/ M").
const SEPARATORS: &[char] = &['-', '/', '~', '|', ':', '·', ',', '.'];

/// Every item of a card, each once: versions, copies, pairs, the user's
/// copies, extras with their HUDs, HUDs, alphas.
pub(super) fn items_of(group: &Group) -> Vec<Uuid> {
    let all = group
        .members
        .iter()
        .chain(group.copies.iter().flat_map(|(_, copies)| copies))
        .chain(group.together.iter().flat_map(|(_, with)| with))
        .chain(group.variations.iter().flat_map(|v| &v.items))
        .chain(
            group
                .extras
                .iter()
                .flat_map(|e| e.members.iter().chain(&e.huds).chain(e.drawn.iter().map(|drawn| &drawn.item))),
        )
        .chain(&group.huds)
        .chain(&group.alphas);
    let mut out: Vec<Uuid> = Vec::new();
    for id in all {
        if !out.contains(id) {
            out.push(*id);
        }
    }
    out
}

/// The card's main piece in every form: its versions, their copies and
/// the user's own copies. The card shows as worn while one of them is.
pub(super) fn main_pieces(group: &Group) -> impl Iterator<Item = &Uuid> {
    group
        .members
        .iter()
        .chain(copies::of_main(group))
        .chain(group.variations.iter().flat_map(|v| &v.items))
}

pub(super) fn worn(group: &Group, worn: &HashSet<Uuid>) -> bool {
    main_pieces(group).any(|id| worn.contains(id))
}

/// The tags along the foot of a card's picture: what goes on with it, its
/// extras by the maker's word ("Bangs", "Hat"), then its alpha and its HUD,
/// and last how often the inventory holds a card's only version. The
/// versions keep the "×N" badge of the picture's corner, and their copies
/// the button of the panel.
pub(super) fn tags(group: &Group, alpha: &str, hud: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for extra in &group.extras {
        let label = extra.label.trim();
        if !label.is_empty() && !out.iter().any(|t| t.eq_ignore_ascii_case(label)) {
            out.push(label.to_owned());
        }
    }
    if !group.alphas.is_empty() {
        out.push(alpha.to_owned());
    }
    if !group.huds.is_empty() {
        out.push(hud.to_owned());
    }
    if let [only] = group.members[..] {
        let count = copies::held(group, only);
        if count > 1 {
            out.push(aurora_i18n::tr!("outfit-studio-card-copies", count = count));
        }
    }
    out
}

/// What tells names apart: each name without the words all of them start
/// with, and without the separator that is left at its start; the whole
/// name for one that would be left empty. "Shop - Lumen - (S Head) (M
/// Breast)" beside "Shop - Lumen - (L Head) (M Breast)" reads "(S Head)
/// (M Breast)", so that versions are never cut too short to be told apart.
pub(super) fn distinct(names: &[&str]) -> Vec<String> {
    let words: Vec<Vec<&str>> = names.iter().map(|n| n.split_whitespace().collect()).collect();
    let shortest = words.iter().map(Vec::len).min().unwrap_or(0);
    let mut common = 0;
    if names.len() > 1 {
        while common < shortest && words.iter().all(|w| w[common].eq_ignore_ascii_case(words[0][common])) {
            common += 1;
        }
    }
    names
        .iter()
        .zip(&words)
        .map(|(name, own)| {
            let rest = own[common.min(own.len())..].join(" ");
            let rest = rest.trim_start_matches(|c: char| SEPARATORS.contains(&c) || c.is_whitespace());
            if rest.is_empty() { name.trim().to_owned() } else { rest.to_owned() }
        })
        .collect()
}

/// A version by its values: "Size S · Boobs +", the row's name as the panel
/// has it before a size or a choice, a body or a pair's word alone; `None`
/// when it has no value to show.
pub(super) fn describe(rows: &[Row], picks: &[Vec<u16>], member: usize) -> Option<String> {
    let own = picks.get(member)?;
    let parts: Vec<String> = rows
        .iter()
        .zip(own)
        .filter_map(|(row, value)| {
            let value = row.values.get(usize::from(*value))?.trim();
            if value.is_empty() {
                return None;
            }
            let bare = row.label.trim().is_empty() || matches!(row.kind, RowKind::Body | RowKind::Pair);
            Some(if bare {
                value.to_owned()
            } else {
                format!("{} {value}", row_label(row))
            })
        })
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// An extra's picks in the main piece's values where its rows are the same
/// (the hat in the hair's size): a row with the same label and kind, the
/// value with the same word. `replace`: the main piece's values win over
/// the extra's own (the size was changed); otherwise only the extra's
/// unpicked rows take them.
pub(super) fn follow_main(
    group: &Group,
    picks: &[Option<u16>],
    extra: &Extra,
    mut own: Vec<Option<u16>>,
    replace: bool,
) -> Vec<Option<u16>> {
    own.resize(extra.rows.len(), None);
    for (r, row) in extra.rows.iter().enumerate() {
        if own[r].is_some() && !replace {
            continue;
        }
        let main = group
            .rows
            .iter()
            .zip(picks)
            .find(|(m, _)| m.kind == row.kind && m.label.trim().eq_ignore_ascii_case(row.label.trim()));
        if let Some((m, Some(value))) = main
            && let Some(word) = m.values.get(usize::from(*value))
            && let Some(at) = row.values.iter().position(|x| x.trim().eq_ignore_ascii_case(word.trim()))
        {
            own[r] = u16::try_from(at).ok();
        }
    }
    own
}

/// The picks of `group` made to fit together after a change: a value that
/// no longer leads to a version is let go, and a row left with a single
/// value that does takes it. `keep`: the row just changed, never let go.
pub(super) fn settle(group: &Group, picks: &mut [Option<u16>], keep: Option<usize>) {
    for _ in 0..=group.rows.len() {
        let mut changed = false;
        for r in 0..group.rows.len().min(picks.len()) {
            if Some(r) == keep {
                continue;
            }
            let open = available(group, picks, r);
            let current = picks[r];
            match current {
                Some(value) if !open.get(usize::from(value)).copied().unwrap_or(false) => {
                    picks[r] = None;
                    changed = true;
                }
                None => {
                    let mut lit = open.iter().enumerate().filter(|(_, on)| **on);
                    if let (Some((only, _)), None) = (lit.next(), lit.next()) {
                        picks[r] = u16::try_from(only).ok();
                        changed = picks[r].is_some();
                    }
                }
                Some(_) => {}
            }
        }
        if !changed {
            break;
        }
    }
}

/// An extra as a card of its own, for its rows and for wearing it alone
/// (`Extra::alone`): its versions with their other sides, rows, HUDs and
/// copies, in the product's folder.
pub(super) fn extra_card(group: &Group, extra: &Extra) -> Group {
    let sides = || extra.together.iter().flat_map(|(_, with)| with);
    let own = |id: &Uuid| extra.members.iter().chain(&extra.huds).chain(sides()).any(|own| own == id);
    Group {
        members: extra.members.clone(),
        folder: group.folder,
        rows: extra.rows.clone(),
        picks: extra.picks.clone(),
        huds: extra.huds.clone(),
        alphas: extra.drawn.iter().map(|drawn| drawn.item).collect(),
        alpha_purposes: vec![Default::default(); extra.drawn.len()],
        drawn: extra.drawn.clone(),
        together: extra.together.clone(),
        copies: group.copies.iter().filter(|(kept, _)| own(kept)).cloned().collect(),
        ..Default::default()
    }
}

/// The worn body as the cards read it (`fit::worn_shape`), for one
/// inventory generation, as `select::worn_body` keeps the brand.
pub(super) fn body(view: &View, st: &mut State) -> Body {
    let generation = view.inv().generation;
    if let Some((seen, body)) = &st.card_body
        && *seen == generation
    {
        return body.clone();
    }
    let body = body_now(view);
    st.card_body = Some((generation, body.clone()));
    body
}

/// `body` where the window's state cannot be changed: the one kept, when
/// it is still the inventory's, else read now.
pub(super) fn body_seen(view: &View, st: &State) -> Body {
    match &st.card_body {
        Some((seen, body)) if *seen == view.inv().generation => body.clone(),
        _ => body_now(view),
    }
}

/// The worn body read now, the viewer's pinned items left out.
pub(super) fn body_now(view: &View) -> Body {
    body_of(view.inv(), view.outfit)
}

pub(super) fn body_of(inv: &Inventory, outfit: &model::cache::Outfit) -> Body {
    let worn = outfit.worn.iter().filter(|w| !outfit.pinned.contains(&w.item));
    let worn: Vec<ItemInfo> = worn.filter_map(|w| studio_inv::item_info(inv, w.item)).collect();
    model::fit::worn_shape(&worn)
}

fn infos(view: &View, ids: &[Uuid]) -> Vec<ItemInfo> {
    ids.iter().filter_map(|id| view.info(*id)).collect()
}

/// Wears `items` and takes `off` off as ONE change, planned as a drop of
/// the items (`drag::plan`, the path `act` takes): one entry in the
/// history, one Undo, each piece on its own place, Always add and the
/// place locks honoured, no piece of the card taking another off. `off`
/// is what the card held that the new choice leaves out (the other size,
/// bangs turned off); what is pinned and the body parts stay. The alpha and
/// the HUD of the cards it replaces come off too (`along`). `shift`: Shift
/// was held on the drop.
pub(super) fn wear(view: &View, out: &mut Out, items: Vec<Uuid>, off: Vec<Uuid>, label: String, shift: bool) {
    if items.is_empty() && off.is_empty() {
        return;
    }
    if view.busy {
        out.message = Some((aurora_i18n::tr!("outfit-studio-msg-queued", name = label), false));
        out.queue = Some(Queued {
            what: Carried::Items(items),
            target: None,
            add: shift,
        });
        return;
    }
    let add = clash::adds(view, shift);
    let what = Carried::Items(items.clone());
    let removable = view.worn_board().take_off(&off).remove;
    let planned = if items.iter().all(|id| view.worn_set.contains(id)) {
        Err(Refusal::AlreadyOn)
    } else {
        drag::plan(view, &what, None, add)
    };
    let mut change = match planned {
        Ok(change) => change,
        Err(Refusal::AlreadyOn) if !removable.is_empty() => board::Change::default(),
        Err(refusal) => {
            out.message = Some((refusal_text(&label, refusal), true));
            return;
        }
    };
    for id in removable {
        if !change.remove.contains(&id) {
            change.remove.push(id);
        }
    }
    change.remove.retain(|id| !items.contains(id));
    along::complete(view, &mut change, &items);
    // only pieces of the card coming off: said as a take off
    let mut text = change_text(view, &change, &label, change.wear.is_empty());
    if let Some(more) = clash::after(view, &what, None, add, &change) {
        text.push(' ');
        text.push_str(&more);
    }
    out.edits.extend(Edit::learnt(&change));
    out.edits.extend(along::put_on(view, &change, &items));
    if let Some(action) = studio_inv::board_action(&change) {
        out.requests.push(Request::Change { action, label });
    }
    out.message = Some((text, false));
    out.goes_with = items.first().copied();
}

/// How a wearing starts, from the card's menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Preset {
    #[default]
    Plain,
    /// "Wear without the HUD".
    NoHud,
    /// "Wear without" an extra that goes on by default (the bangs).
    Without(usize),
}

impl Preset {
    pub(super) fn apply(self, choice: &mut Choice) {
        match self {
            Preset::Plain => {}
            Preset::NoHud => {
                choice.huds.clear();
                choice.follow_huds = false;
            }
            Preset::Without(at) => {
                if let Some(extra) = choice.extras.get_mut(at) {
                    *extra = None;
                }
            }
        }
    }
}

/// What the panel asks for once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// Wear the picks.
    Wear,
    /// Wear exactly this copy of the user's (`Group::variations`).
    Variation(usize),
    /// Wear the maker's own in place of the user's copy.
    Original,
    /// Nothing to wear: a dialog of the user's versions took over
    /// (`my_versions`).
    Close,
}

/// The panel's picks, kept from frame to frame while it is open.
#[derive(Clone, Debug, Default)]
pub(super) struct Picked {
    /// The model's choice: a value per row, the extras on with their
    /// values, the HUDs.
    pub(super) choice: Choice,
    /// The version picked in the grid of a card without rows.
    member: Option<Uuid>,
    /// Per extra without rows and with several versions: the one picked.
    extra_members: Vec<Option<Uuid>>,
    /// A further copy of the version, worn in its place ("3 copies").
    copy: Option<Uuid>,
    /// Per extra: the user's own copy of it picked in place of the original
    /// (a `Group::variations` index, `swaps`).
    extra_copy: Vec<Option<usize>>,
    /// The body rows nothing settled when the panel opened: a pick there is
    /// remembered for the store (`Change::StoreBody`).
    open_body: Vec<usize>,
    /// The list of copies is open.
    copies_open: bool,
}

/// `choice` with a value per row and an entry per extra of `group`, its
/// HUDs the group's own.
fn fit_choice(group: &Group, choice: &mut Choice) {
    choice.picks.resize(group.rows.len(), None);
    choice.extras.resize(group.extras.len(), None);
    for (own, extra) in choice.extras.iter_mut().zip(&group.extras) {
        if let Some(own) = own {
            own.resize(extra.rows.len(), None);
        }
    }
    choice.huds.retain(|hud| group.huds.contains(hud));
}

impl Picked {
    /// The panel's first picks: what `start` marks, else what is worn of the
    /// card. A card worn opens on what it wears (its version, the extras and
    /// HUDs on it), to change it; otherwise on the start's values, a HUD
    /// worn already kept. A grid starts on the version made for the body.
    pub(super) fn new(view: &View, group: &Group, start: &Start, body: &Body, preset: Preset) -> Self {
        let set = view.worn_set;
        let mut choice = start.choice.clone();
        fit_choice(group, &mut choice);
        let card_worn = self::worn(group, view.worn_set);
        let worn_copy = group
            .copies
            .iter()
            .filter(|(kept, _)| group.members.contains(kept))
            .find_map(|(member, copies)| copies.iter().find(|c| set.contains(*c)).map(|c| (*member, *c)));
        let worn_member = group
            .members
            .iter()
            .copied()
            .find(|m| set.contains(m))
            .or(worn_copy.map(|(m, _)| m));
        if let Some(member) = worn_member
            && let Some(at) = group.members.iter().position(|m| *m == member)
            && let Some(own) = group.picks.get(at)
        {
            choice.picks = own.iter().map(|v| Some(*v)).collect();
            choice.picks.resize(group.rows.len(), None);
        }
        for (i, extra) in group.extras.iter().enumerate() {
            if let Some(at) = extra.members.iter().position(|m| set.contains(m)) {
                choice.extras[i] = Some(
                    extra
                        .picks
                        .get(at)
                        .map_or_else(|| vec![None; extra.rows.len()], |own| own.iter().map(|v| Some(*v)).collect()),
                );
            } else if card_worn {
                choice.extras[i] = None;
            } else if let Some(own) = choice.extras[i].take() {
                choice.extras[i] = Some(follow_main(group, &choice.picks, extra, own, false));
            }
        }
        let worn_huds: Vec<Uuid> = group.huds.iter().copied().filter(|h| set.contains(h)).collect();
        if card_worn {
            choice.huds = worn_huds;
            choice.follow_huds = false;
        } else {
            for hud in worn_huds {
                if !choice.huds.contains(&hud) {
                    choice.huds.push(hud);
                    choice.follow_huds = false;
                }
            }
        }
        let mut extra_members: Vec<Option<Uuid>> = group
            .extras
            .iter()
            .map(|e| {
                e.members
                    .iter()
                    .copied()
                    .find(|m| set.contains(m))
                    .or_else(|| e.members.first().copied().filter(|_| e.members.len() == 1))
            })
            .collect();
        // the user's own copy of an extra: the one worn, else the one worn last
        let mut extra_copy = vec![None; group.extras.len()];
        let last = |id: &Uuid| view.data.items.get(id).and_then(|m| m.last_worn).unwrap_or(0);
        for (v, swap) in swaps(view, group).into_iter().enumerate() {
            let Some((at, pairs)) = swap else {
                continue;
            };
            let copy_worn = pairs.iter().any(|(_, c)| set.contains(c));
            let original_worn = pairs.iter().any(|(o, _)| set.contains(o));
            let copy_last = pairs.iter().map(|(_, c)| last(c)).max().unwrap_or(0);
            let original_last = pairs.iter().map(|(o, _)| last(o)).max().unwrap_or(0);
            let Some(slot) = extra_copy.get_mut(at) else {
                continue;
            };
            if copy_worn || (!original_worn && slot.is_none() && copy_last > original_last) {
                *slot = Some(v);
            }
            let original = pairs.iter().find(|(_, c)| set.contains(c)).map(|(o, _)| *o);
            if original.is_some() && !original_worn {
                extra_members[at] = original;
            }
            if copy_worn
                && let (Some(own), Some(extra)) = (choice.extras.get_mut(at), group.extras.get(at))
                && own.is_none()
            {
                // the picks of the version it is a copy of
                let at = original.and_then(|o| extra.members.iter().position(|m| *m == o));
                let picks = at.and_then(|at| extra.picks.get(at));
                *own = Some(picks.map_or_else(|| vec![None; extra.rows.len()], |own| own.iter().map(|v| Some(*v)).collect()));
            }
        }
        settle(group, &mut choice.picks, None);
        let open_body = group
            .rows
            .iter()
            .enumerate()
            .filter(|(r, row)| row.kind == RowKind::Body && choice.picks.get(*r).copied().flatten().is_none())
            .map(|(r, _)| r)
            .collect();
        let member = worn_member
            .or_else(|| group.members.first().copied().filter(|_| group.members.len() == 1))
            .or_else(|| {
                let brand = body.brand.filter(|_| group.rows.is_empty())?;
                model::variants::pick(&infos(view, &group.members), brand)
            });
        let copy = worn_copy.map(|(_, c)| c);
        preset.apply(&mut choice);
        Self {
            choice,
            member,
            extra_members,
            copy,
            extra_copy,
            open_body,
            copies_open: false,
        }
    }

    /// The picks made to fit `group` again (the inventory changed while
    /// the panel was open).
    fn fit(&mut self, group: &Group) {
        fit_choice(group, &mut self.choice);
        self.extra_members.resize(group.extras.len(), None);
        self.extra_copy.resize(group.extras.len(), None);
        self.open_body.retain(|r| *r < group.rows.len());
    }

    /// The version the picks stand for.
    fn current(&self, group: &Group) -> Option<Uuid> {
        if group.rows.is_empty() {
            self.member
                .or_else(|| group.members.first().copied().filter(|_| group.members.len() == 1))
        } else {
            version(group, &self.choice.picks)
        }
    }

    /// Whether every choice is made: a version, and each extra turned on
    /// with a version of its own.
    fn ready(&self, group: &Group, extra_cards: &[Group]) -> bool {
        if self.current(group).is_none() {
            return false;
        }
        group.extras.iter().enumerate().all(|(i, extra)| match self.choice.extras.get(i) {
            Some(Some(_)) if extra.rows.is_empty() => extra.members.len() <= 1 || self.extra_members.get(i).copied().flatten().is_some(),
            Some(Some(picks)) => extra_cards.get(i).is_some_and(|card| version(card, picks).is_some()),
            _ => true,
        })
    }

    /// What wearing the picks puts on (`variants::wear_items`), with the
    /// version picked in a grid, the copy picked in place of its version,
    /// and the user's own copy of an extra in place of the original.
    pub(super) fn items(&self, view: &View, group: &Group, body: &Body) -> Vec<Uuid> {
        // the model's choice holds no grid pick: the card it wears is the
        // one of that version alone
        let mut alone: Option<Group> = None;
        if group.rows.is_empty() && group.members.len() > 1 {
            let Some(member) = self.member else {
                return Vec::new();
            };
            let alone = alone.get_or_insert_with(|| group.clone());
            alone.fits = member_fits(group, member).into_iter().collect();
            alone.members = vec![member];
        }
        for (i, extra) in group.extras.iter().enumerate() {
            if extra.rows.is_empty()
                && extra.members.len() > 1
                && let Some(Some(member)) = self.extra_members.get(i)
                && let Some(own) = alone.get_or_insert_with(|| group.clone()).extras.get_mut(i)
            {
                own.members = vec![*member];
            }
        }
        let mut items = wear_items(alone.as_ref().unwrap_or(group), &self.choice, body);
        if let Some(copy) = self.copy
            && let Some((member, _)) = group.copies.iter().find(|(_, copies)| copies.contains(&copy))
        {
            swap(&mut items, *member, copy);
        }
        let swaps = swaps(view, group);
        for (i, picked) in self.extra_copy.iter().enumerate() {
            if let Some(v) = picked
                && let Some(Some((at, pairs))) = swaps.get(*v)
                && *at == i
            {
                for (original, copy) in pairs {
                    swap(&mut items, *original, *copy);
                }
            }
        }
        items
    }
}

/// The bodies a version of the card fits.
fn member_fits(group: &Group, member: Uuid) -> Option<Vec<Fit>> {
    let at = group.members.iter().position(|m| *m == member)?;
    group.fits.get(at).cloned()
}

fn swap(items: &mut [Uuid], from: Uuid, to: Uuid) {
    if let Some(slot) = items.iter_mut().find(|id| **id == from) {
        *slot = to;
    }
}

/// The extra a version of the user's holds copies of, each original with its
/// copy (`swaps`).
type Swap = Option<(usize, Vec<(Uuid, Uuid)>)>;

/// The user's own copies that only hold copies of an extra's pieces, by
/// name (the original bangs beside the user's bangs in "New Folder"):
/// per variation, the extra and each original paired with its copy. The
/// panel offers them as a small choice beside the extra rather than in
/// "My versions".
fn swaps(view: &View, group: &Group) -> Vec<Swap> {
    let name = |id: &Uuid| view.name_ref(*id).trim().to_lowercase();
    group
        .variations
        .iter()
        .map(|var| {
            let mut extra = None;
            let mut pairs = Vec::new();
            for item in &var.items {
                let own = name(item);
                let found = group
                    .extras
                    .iter()
                    .enumerate()
                    .find_map(|(i, e)| e.members.iter().find(|m| name(m) == own).map(|m| (i, *m)));
                match found {
                    Some((i, original)) if extra.is_none_or(|at| at == i) => {
                        extra = Some(i);
                        pairs.push((original, *item));
                    }
                    _ => return None,
                }
            }
            extra.map(|i| (i, pairs))
        })
        .collect()
}

/// A row's name in the user's language: the word for its kind when the
/// cards give it none, the words they give a row themselves ("Feet", "Look";
/// `variants::Row::label`), and any other label, the maker's own, as it is
/// written.
fn row_label(row: &Row) -> &str {
    match row.label.trim() {
        "" => match row.kind {
            RowKind::Body => aurora_i18n::tr!("outfit-studio-card-row-body"),
            RowKind::Size => aurora_i18n::tr!("outfit-studio-card-row-size"),
            RowKind::Colour => aurora_i18n::tr!("outfit-studio-card-row-colour"),
            RowKind::Choice | RowKind::Pair => aurora_i18n::tr!("outfit-studio-card-row-option"),
        },
        "Body" => aurora_i18n::tr!("outfit-studio-card-row-body"),
        "Size" => aurora_i18n::tr!("outfit-studio-card-row-size"),
        "Color" | "Colour" => aurora_i18n::tr!("outfit-studio-card-row-colour"),
        "Chest" => aurora_i18n::tr!("outfit-studio-card-row-chest"),
        "Feet" => aurora_i18n::tr!("outfit-studio-card-row-feet"),
        "Strength" => aurora_i18n::tr!("outfit-studio-card-row-strength"),
        "Area" => aurora_i18n::tr!("outfit-studio-card-row-area"),
        "Ears" => aurora_i18n::tr!("outfit-studio-card-row-ears"),
        "Head" => aurora_i18n::tr!("outfit-studio-card-row-head"),
        "Look" => aurora_i18n::tr!("outfit-studio-card-row-look"),
        "Style" => aurora_i18n::tr!("outfit-studio-card-row-style"),
        "Number" => aurora_i18n::tr!("outfit-studio-card-row-number"),
        "Version" => aurora_i18n::tr!("outfit-studio-card-row-version"),
        "Gender" => aurora_i18n::tr!("outfit-studio-card-row-gender"),
        "Thighs" => aurora_i18n::tr!("outfit-studio-card-row-thighs"),
        "Tone" => aurora_i18n::tr!("outfit-studio-card-row-tone"),
        label => label,
    }
}

/// A row's value as its button shows it: as the maker wrote it, and for the
/// versions that name none (`variants::Row::values`) "Standard", in a Body
/// row "Any body".
fn value_label(kind: RowKind, value: &str) -> &str {
    match (value.trim(), kind) {
        ("", RowKind::Body) => aurora_i18n::tr!("outfit-studio-variant-any-body"),
        ("", _) => aurora_i18n::tr!("outfit-studio-card-value-standard"),
        (value, _) => value,
    }
}

/// The longest start of `text` that `fits`, an ellipsis after it; the text
/// itself when it fits whole. One letter at least.
fn shorten(text: &str, fits: impl Fn(&str) -> bool) -> String {
    let text = text.trim();
    if fits(text) {
        return text.to_owned();
    }
    let cut = |chars: usize| {
        let start: String = text.chars().take(chars).collect();
        format!("{}…", start.trim_end())
    };
    let (mut short, mut long) = (1, text.chars().count());
    // the most letters that fit are at `short` or before `long`
    while short + 1 < long {
        let middle = usize::midpoint(short, long);
        if fits(&cut(middle)) {
            short = middle;
        } else {
            long = middle;
        }
    }
    cut(short)
}

/// A name as a pill shows it, cut to `PILL_CHARS` and to the panel's width.
pub(super) fn pill_label(ui: &egui::Ui, icon: &str, name: &str) -> String {
    let room = ui.max_rect().width();
    shorten(name, |text| {
        text.chars().count() <= PILL_CHARS && widgets::filter_pill_width(ui, icon, text) <= room
    })
}

fn heading(ui: &mut egui::Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(NAME_SIZE).strong().color(p.muted));
}

fn grid_width(count: usize) -> f32 {
    let columns = count.clamp(1, PER_ROW);
    columns as f32 * CELL + (columns - 1) as f32 * CELL_GAP
}

/// A card whose grid click wears at once, as before the rows: nothing else
/// to choose in its panel.
fn simple(group: &Group) -> bool {
    group.extras.is_empty() && group.huds.len() <= 1 && group.variations.is_empty() && group.copies.is_empty()
}

/// The panel of a card, once a frame: its name, a line on what to do, the
/// rows of choices (or the grid of versions), the copies, the extras, the
/// HUDs, the user's own copies and Wear; what it asks for, if anything.
/// `alone`: an extra's own card (a crown worn without the hair).
#[allow(clippy::too_many_arguments)]
pub(super) fn panel(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    group: &Group,
    picked: &mut Picked,
    body: &Body,
    title: &str,
    alone: bool,
) -> Option<Ask> {
    picked.fit(group);
    let extra_cards: Vec<Group> = group.extras.iter().map(|e| extra_card(group, e)).collect();
    let swaps = swaps(view, group);
    let grid = group.rows.is_empty() && group.members.len() > 1;
    let fitting = body
        .brand
        .filter(|_| grid)
        .and_then(|brand| model::variants::pick(&infos(view, &group.members), brand).map(|v| (brand, v)));
    let width = if grid {
        grid_width(group.members.len()).max(PANEL_MIN)
    } else {
        PANEL_WIDTH
    };
    ui.set_width(width);
    ui.add(egui::Label::new(RichText::new(title).size(13.0).strong().color(p.ink)).wrap());
    let hint = if alone {
        aurora_i18n::tr!("outfit-studio-card-hint-extra").to_owned()
    } else if let Some(brand) = body.brand.filter(|_| !picked.open_body.is_empty()) {
        aurora_i18n::tr!("outfit-studio-card-hint-body", body = brand.name())
    } else if grid {
        match fitting {
            Some((brand, _)) => aurora_i18n::tr!("outfit-studio-variant-pick-body", brand = brand.name()),
            None => aurora_i18n::tr!("outfit-studio-variant-pick-hint").to_owned(),
        }
    } else {
        aurora_i18n::tr!("outfit-studio-card-hint").to_owned()
    };
    ui.add(egui::Label::new(RichText::new(hint).size(NAME_SIZE).color(p.muted)).wrap());
    ui.add_space(6.0);
    let max_height = (ui.ctx().content_rect().height() * 0.7 - 90.0).clamp(160.0, 520.0);
    let mut ask = None;
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt("outfit_studio_card_panel")
        .max_height(max_height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.set_width(width);
            if !group.rows.is_empty() {
                let copied: Vec<bool> = (0..group.extras.len()).map(|i| on_copy(group, &swaps, picked, i)).collect();
                if rows(ui, p, group, &mut picked.choice.picks, "card") {
                    picked.copy = None;
                    follow_all(group, &extra_cards, &swaps, &copied, picked);
                }
            } else if grid && let Some(clicked) = versions(ui, p, view, st, group, picked.member, fitting.map(|(_, v)| v)) {
                picked.member = Some(clicked);
                picked.copy = None;
                if simple(group) {
                    ask = Some(Ask::Wear);
                }
            }
            copies(ui, p, view, group, picked);
            extras(ui, p, view, group, &extra_cards, &swaps, picked);
            huds(ui, p, view, group, picked, body);
            if let Some(asked) = variations(ui, p, view, st, group, picked, &swaps) {
                ask = Some(asked);
            }
        });
    ui.add_space(8.0);
    let ready = picked.ready(group, &extra_cards);
    let resp = widgets::action_button_if(
        ui,
        p,
        "shirt-filled",
        aurora_i18n::tr!("outfit-studio-wear"),
        widgets::ActionKind::Primary,
        Vec2::new(width, 0.0),
        ready,
    );
    if !ready {
        resp.on_hover_text(aurora_i18n::tr!("outfit-studio-card-wear-tip-missing"));
    } else if resp.on_hover_text(aurora_i18n::tr!("outfit-studio-card-pick-tip")).clicked() {
        ask = Some(Ask::Wear);
    }
    ask
}

/// The rows of `group`: a line per choice, its name then its values; true
/// when a value was picked. The other rows are made to fit it (`settle`).
pub(super) fn rows(ui: &mut egui::Ui, p: &Palette, group: &Group, picks: &mut [Option<u16>], salt: &str) -> bool {
    let all: Vec<usize> = (0..group.rows.len()).collect();
    some_rows(ui, p, group, picks, salt, &all)
}

/// `rows` with only those of `shown`; the others keep their picks.
fn some_rows(ui: &mut egui::Ui, p: &Palette, group: &Group, picks: &mut [Option<u16>], salt: &str, shown: &[usize]) -> bool {
    let mut changed = None;
    for (r, row) in group.rows.iter().enumerate().filter(|(r, _)| shown.contains(r)) {
        let open = available(group, picks, r);
        let Some(slot) = picks.get_mut(r) else {
            break;
        };
        ui.push_id((salt, r), |ui| {
            if value_row(ui, p, row, &open, slot) {
                changed = Some(r);
            }
        });
    }
    if let Some(r) = changed {
        settle(group, picks, Some(r));
    }
    changed.is_some()
}

/// One row of choices: its name in a column, cut to it (the whole one in
/// its tooltip), then its values; a value no version has with the other
/// picks greyed out. The name stands out while nothing is picked: these are
/// the rows Wear still waits for. True when a value was picked.
fn value_row(ui: &mut egui::Ui, p: &Palette, row: &Row, open: &[bool], picked: &mut Option<u16>) -> bool {
    let missing = aurora_i18n::tr!("outfit-studio-card-value-missing");
    let values: Vec<(&str, Option<&str>)> = row
        .values
        .iter()
        .enumerate()
        .map(|(i, v)| (value_label(row.kind, v), (!open.get(i).copied().unwrap_or(true)).then_some(missing)))
        .collect();
    let mut clicked = None;
    let color = if picked.is_none() { p.ink } else { p.muted };
    ui.horizontal_top(|ui| {
        // (from the left, under the title: `add_sized` would centre it)
        let column = Vec2::new(LABEL_WIDTH, LINE_HEIGHT);
        ui.allocate_ui_with_layout(column, egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_size(column);
            ui.add(egui::Label::new(RichText::new(row_label(row)).size(12.0).color(color)).truncate());
        });
        ui.vertical(|ui| clicked = segmented_lines(ui, p, &values, picked.map(usize::from)));
    });
    if let Some(value) = clicked.and_then(|v| u16::try_from(v).ok()) {
        *picked = Some(value);
        return true;
    }
    false
}

/// `values` as segmented buttons on as many lines as the room needs, the
/// one `chosen` lit: each with the tooltip that says why it cannot be
/// picked, if it cannot. A value wider than the room is cut to it, the
/// whole one in its tooltip while it can be picked. The value clicked.
fn segmented_lines(ui: &mut egui::Ui, p: &Palette, values: &[(&str, Option<&str>)], chosen: Option<usize>) -> Option<usize> {
    let room = ui.available_width().max(1.0);
    let width = |ui: &egui::Ui, text: &str| widgets::segmented_size(ui, &[(text, true)]).x;
    // the ends of a line's track, which `segmented_size` counts once a line
    let ends = widgets::segmented_size(ui, &[]).x;
    let shown: Vec<String> = values
        .iter()
        .map(|(value, _)| shorten(value, |text| width(ui, text) <= room))
        .collect();
    let mut clicked = None;
    let mut start = 0;
    while start < shown.len() {
        // as many values as the line holds, one at least
        let mut end = start;
        let mut used = ends;
        while end < shown.len() {
            let w = width(ui, &shown[end]) - ends;
            if end > start && used + w > room {
                break;
            }
            used += w;
            end += 1;
        }
        let options: Vec<(&str, bool)> = shown[start..end].iter().map(|s| (s.as_str(), true)).collect();
        let disabled: Vec<Option<&str>> = values[start..end].iter().map(|(_, why)| *why).collect();
        let mut selected = chosen.filter(|v| (start..end).contains(v)).map_or(usize::MAX, |v| v - start);
        let line = ui.push_id(start, |ui| {
            if widgets::segmented_with_disabled(ui, p, &mut selected, &options, &disabled) {
                clicked = Some(start + selected);
            }
        });
        // a value cut short fills its line alone
        if let ([(value, None)], [short]) = (&values[start..end], &shown[start..end])
            && value.trim() != short
        {
            line.response.on_hover_text(*value);
        }
        start = end;
    }
    clicked
}

/// The grid of a card's versions when no rows tell them apart: each one's
/// picture, what tells its name apart (`distinct`, wrapped, the whole name
/// in its tooltip) and the bodies it names; the one picked outlined, the
/// one made for the worn body named in the accent. The version clicked.
fn versions(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    group: &Group,
    chosen: Option<Uuid>,
    fitting: Option<Uuid>,
) -> Option<Uuid> {
    let names: Vec<&str> = group.members.iter().map(|m| view.name_ref(*m)).collect();
    let short = distinct(&names);
    let count = group.members.len();
    let columns = count.clamp(1, PER_ROW);
    let rows = count.div_ceil(columns);
    let (name_row, bodies_row) = ui.ctx().fonts_mut(|f| {
        (
            f.row_height(&egui::FontId::proportional(NAME_SIZE)),
            f.row_height(&egui::FontId::proportional(BODIES_SIZE)),
        )
    });
    let cell_height = CELL + NAME_ROWS as f32 * name_row + bodies_row + 10.0;
    let width = grid_width(count);
    let mut clicked = None;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = CELL_GAP;
        for row in 0..rows {
            let (row_rect, _) = ui.allocate_exact_size(Vec2::new(width, cell_height), Sense::hover());
            for col in 0..columns {
                let at = row * columns + col;
                let Some(version) = group.members.get(at).copied() else {
                    break;
                };
                let rect = Rect::from_min_size(
                    row_rect.min + Vec2::new(col as f32 * (CELL + CELL_GAP), 0.0),
                    Vec2::new(CELL, cell_height),
                );
                let marks = (chosen == Some(version), fitting == Some(version));
                if cell(ui, p, view, st, version, (short[at].as_str(), names[at]), rect, marks) {
                    clicked = Some(version);
                }
            }
        }
    });
    clicked
}

/// One version of the grid; true when clicked. `name`: what tells it
/// apart, and its whole name. `marks`: picked, made for the worn body.
#[allow(clippy::too_many_arguments)]
fn cell(
    ui: &mut egui::Ui,
    p: &Palette,
    view: &View,
    st: &mut State,
    id: Uuid,
    name: (&str, &str),
    rect: Rect,
    marks: (bool, bool),
) -> bool {
    let (chosen, fitting) = marks;
    let worn = view.worn_set.contains(&id);
    let resp = ui.interact(rect, egui::Id::unique(("outfit_studio_card_cell", id)), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    let radius = ui.visuals().window_corner_radius;
    let face = match (chosen, hovered) {
        (true, _) => p.violet.gamma_multiply(0.28),
        (false, true) => p.raised,
        (false, false) => p.field,
    };
    painter.rect_filled(rect, radius, face);
    let pic = Rect::from_min_size(rect.min, Vec2::splat(rect.width()));
    match item_picture(st, view, id) {
        Some(texture) => {
            paint_cover(ui, pic, texture);
            extra_icons::corner(ui, p, view, id, pic, worn);
        }
        None => placeholder::paint(ui, p, pic, name.1, view.glyph(id, p)),
    }
    if worn {
        let bar = Rect::from_min_max(pos2(pic.left(), pic.bottom() - cards::WORN_BAR), pic.max);
        painter.rect_filled(bar, 0.0, p.violet);
    }
    let inset = 5.0;
    let mut job = egui::text::LayoutJob::simple(
        name.0.to_owned(),
        egui::FontId::proportional(NAME_SIZE),
        p.ink,
        (rect.width() - 2.0 * inset).max(1.0),
    );
    job.wrap.max_rows = NAME_ROWS;
    job.wrap.overflow_character = Some('…');
    let galley = painter.layout_job(job);
    painter.galley(pos2(rect.left() + inset, pic.bottom() + 3.0), galley, p.ink);
    // the bodies it is made for, as "Fits my body" reads them
    let bodies = view.info(id).map(|info| model::fit::item_brands(&info)).unwrap_or_default();
    let bodies = if bodies.is_empty() {
        aurora_i18n::tr!("outfit-studio-variant-any-body").to_owned()
    } else {
        bodies.iter().map(|b| b.name()).collect::<Vec<_>>().join(", ")
    };
    painter.text(
        pos2(rect.left() + inset, rect.bottom() - 4.0),
        egui::Align2::LEFT_BOTTOM,
        bodies,
        egui::FontId::proportional(BODIES_SIZE),
        if fitting { p.violet_light } else { p.muted },
    );
    if chosen {
        painter.rect_stroke(rect, radius, egui::Stroke::new(2.0, p.violet_light), egui::StrokeKind::Inside);
    } else if hovered {
        painter.rect_stroke(
            rect,
            radius,
            egui::Stroke::new(1.0, p.violet_light.gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }
    let tip = if worn {
        aurora_i18n::tr!("outfit-studio-variant-worn-tip")
    } else {
        aurora_i18n::tr!("outfit-studio-variant-wear-tip")
    };
    resp.on_hover_text(format!("{}\n{tip}", name.1)).clicked()
}

/// "N copies" under the version picked when the product was unpacked more
/// than once: a click (or a right-click) lists the copies, each by the
/// date it was unpacked when the inventory knows it, the one the card
/// wears first; the copy picked is worn in its place.
fn copies(ui: &mut egui::Ui, p: &Palette, view: &View, group: &Group, picked: &mut Picked) {
    let Some(member) = picked.current(group) else {
        return;
    };
    let Some((_, others)) = group.copies.iter().find(|(m, copies)| *m == member && !copies.is_empty()) else {
        return;
    };
    ui.add_space(6.0);
    let label = aurora_i18n::tr!("outfit-studio-card-copies", count = others.len() + 1);
    let resp = widgets::action_button(ui, p, "copy-filled", &label, widgets::ActionKind::Flat, Vec2::ZERO)
        .on_hover_text(aurora_i18n::tr!("outfit-studio-card-copies-tip"));
    if resp.clicked() || resp.secondary_clicked() {
        picked.copies_open = !picked.copies_open;
    }
    if !picked.copies_open {
        return;
    }
    let inv = view.inv();
    for (n, copy) in std::iter::once(member).chain(others.iter().copied()).enumerate() {
        let item = inv.items.get(&copy);
        let date = item.map_or(0, |it| it.created_at);
        let mut text = if date > 0 {
            aurora_i18n::tr!("outfit-studio-card-copy-dated", date = aurora_net::inventory::created_date(date))
        } else {
            aurora_i18n::tr!("outfit-studio-card-copy-plain", number = n + 1)
        };
        if copy == member {
            text = aurora_i18n::tr!("outfit-studio-card-copy-main", copy = text);
        }
        let selected = picked.copy.map_or(copy == member, |c| c == copy);
        let resp = widgets::radio(ui, p, selected, text);
        let folder = item.map_or("", |it| view.name_ref(it.parent));
        let resp = if folder.is_empty() { resp } else { resp.on_hover_text(folder) };
        if resp.clicked() {
            picked.copy = (copy != member).then_some(copy);
        }
    }
}

/// The picks of the extras after a change of the main piece's, whose values
/// they take. The user's own copy of one (`copied`) keeps the colour it was
/// made in, unless there is one of the new colour too.
fn follow_all(group: &Group, cards: &[Group], swaps: &[Swap], copied: &[bool], picked: &mut Picked) {
    for (i, (extra, card)) in group.extras.iter().zip(cards).enumerate() {
        let Some(Some(own)) = picked.choice.extras.get(i).cloned() else {
            continue;
        };
        let follow = |keep_colour: bool| {
            let mut new = follow_main(group, &picked.choice.picks, extra, own.clone(), true);
            for (r, _) in extra
                .rows
                .iter()
                .enumerate()
                .filter(|(_, row)| keep_colour && row.kind == RowKind::Colour)
            {
                new[r] = own.get(r).copied().flatten();
            }
            settle(card, &mut new, None);
            new
        };
        let (new, kept) = (follow(false), follow(true));
        picked.choice.extras[i] = Some(new);
        if copied.get(i) == Some(&true) && !on_copy(group, swaps, picked, i) {
            picked.choice.extras[i] = Some(kept);
        }
    }
}

/// Whether extra `i` goes on in the user's own copy picked for it: the
/// version its picks lead to is the one that was copied.
fn on_copy(group: &Group, swaps: &[Swap], picked: &Picked, i: usize) -> bool {
    let (Some(extra), Some(Some(own)), Some(Some(copy))) = (group.extras.get(i), picked.choice.extras.get(i), picked.extra_copy.get(i))
    else {
        return false;
    };
    let now = if extra.rows.is_empty() {
        picked.extra_members.get(i).copied().flatten()
    } else {
        model::variants::extra_version(group, &picked.choice.picks, extra, own)
    };
    let of_it = |pairs: &[(Uuid, Uuid)]| pairs.iter().any(|(original, _)| Some(*original) == now);
    swaps
        .get(*copy)
        .and_then(Option::as_ref)
        .is_some_and(|(at, pairs)| *at == i && of_it(pairs))
}

/// Takes the user's own copy `copy` of extra `i`, in the version it was made
/// of, or with `None` the original, which follows the main piece again.
fn pick_copy(group: &Group, card: &Group, swaps: &[Swap], picked: &mut Picked, i: usize, copy: Option<usize>) {
    let was = on_copy(group, swaps, picked, i);
    let (Some(extra), Some(slot)) = (group.extras.get(i), picked.extra_copy.get_mut(i)) else {
        return;
    };
    *slot = copy;
    if on_copy(group, swaps, picked, i) {
        return;
    }
    let Some(Some(own)) = picked.choice.extras.get_mut(i) else {
        return;
    };
    let picks_of = |original: Uuid| extra.members.iter().position(|m| *m == original).and_then(|at| extra.picks.get(at));
    // of several the one nearest to what is picked: its size before its colour
    let near = |original: Uuid| -> usize {
        let rows = extra.rows.iter().zip(own.iter()).zip(picks_of(original).into_iter().flatten());
        rows.filter(|((_, own), v)| **own == Some(**v))
            .map(|((row, _), _)| if row.kind == RowKind::Colour { 1 } else { 10 })
            .sum()
    };
    let pairs = copy.and_then(|copy| swaps.get(copy)?.as_ref()).map(|(_, pairs)| pairs);
    match pairs.and_then(|pairs| pairs.iter().rev().map(|(original, _)| *original).max_by_key(|o| near(*o))) {
        Some(original) => {
            if let Some(picks) = picks_of(original) {
                *own = picks.iter().map(|v| Some(*v)).collect();
                own.resize(extra.rows.len(), None);
            }
            if let Some(member) = picked.extra_members.get_mut(i) {
                *member = Some(original);
            }
        }
        None if was => {
            let mut new = follow_main(group, &picked.choice.picks, extra, own.clone(), true);
            settle(card, &mut new, None);
            *own = new;
        }
        None => {}
    }
}

/// The main piece's row of colours an extra's `row` takes its colour from,
/// with its place.
fn main_colour<'a>(group: &'a Group, row: &Row) -> Option<(usize, &'a Row)> {
    let same = |m: &Row| m.kind == RowKind::Colour && m.label.trim().eq_ignore_ascii_case(row.label.trim());
    group.rows.iter().enumerate().find(|(_, m)| row.kind == RowKind::Colour && same(m))
}

/// Which rows of an extra the panel shows, `own` its picks: all but the
/// colour it takes from the main piece (`follow_main`), like the waistband of
/// a kit of tights, unless it does not come in the colour picked.
fn own_rows(group: &Group, picks: &[Option<u16>], rows: &[Row], own: Option<&[Option<u16>]>) -> Vec<usize> {
    let text = |row: &Row, value: u16| row.values.get(usize::from(value)).map(|v| v.trim().to_lowercase());
    let follows = |(r, row): (usize, &Row)| {
        main_colour(group, row).is_some_and(|(at, m)| {
            let taken = own.and_then(|own| own.get(r).copied().flatten());
            let main = picks.get(at).copied().flatten();
            main.is_none_or(|p| own.is_none() || taken.is_some_and(|t| text(row, t) == text(m, p)))
        })
    };
    (0..rows.len()).filter(|r| !follows((*r, &rows[*r]))).collect()
}

/// An extra with a single choice of its own beside the colour it takes from
/// the main piece, as one row: "Waistband: None, Standard, Scallop". `r` is
/// the row of that choice; `own` the extra's picks, `None` while it is off.
fn extra_row(
    ui: &mut egui::Ui,
    p: &Palette,
    (group, picks): (&Group, &[Option<u16>]),
    extra: &Extra,
    card: &Group,
    r: usize,
    own: &mut Option<Vec<Option<u16>>>,
) {
    let Some(row) = card.rows.get(r) else {
        return;
    };
    let none = aurora_i18n::tr!("outfit-studio-card-value-none").to_owned();
    let line = Row {
        label: extra.label.clone(),
        kind: row.kind,
        values: std::iter::once(none).chain(row.values.iter().cloned()).collect(),
    };
    let mut on = follow_main(group, picks, extra, own.clone().unwrap_or_default(), true);
    let open: Vec<bool> = std::iter::once(true).chain(available(card, &on, r)).collect();
    let mut picked = Some(own.as_ref().and_then(|own| own.get(r).copied().flatten()).map_or(0, |v| v + 1));
    if value_row(ui, p, &line, &open, &mut picked) {
        *own = picked.and_then(|v| v.checked_sub(1)).map(|value| {
            on[r] = Some(value);
            settle(card, &mut on, Some(r));
            on
        });
    }
}

/// The extras of a card: a switch each, on for those that go on with it
/// (bangs), off for the others (a tie, a hat); turned on, its own rows (in
/// the main piece's size where it has the same), its versions when no row
/// tells them apart, and the user's own copy of it as a small choice. One
/// that takes the main piece's colour shows no row for it (`own_rows`).
fn extras(ui: &mut egui::Ui, p: &Palette, view: &View, group: &Group, extra_cards: &[Group], swaps: &[Swap], picked: &mut Picked) {
    if group.extras.is_empty() {
        return;
    }
    ui.add_space(8.0);
    heading(ui, p, aurora_i18n::tr!("outfit-studio-card-with-it"));
    for (i, extra) in group.extras.iter().enumerate() {
        let Some(card) = extra_cards.get(i) else {
            break;
        };
        ui.push_id(("outfit_studio_card_extra", i), |ui| {
            let own = picked.choice.extras.get(i).and_then(|own| own.as_deref());
            let mut shown = own_rows(group, &picked.choice.picks, &card.rows, own);
            // the user's own copy has the colour it was made in
            if on_copy(group, swaps, picked, i) {
                shown.retain(|r| main_colour(group, &card.rows[*r]).is_none());
            }
            if let [r] = shown[..]
                && card.rows.len() > 1
                && let Some(own) = picked.choice.extras.get_mut(i)
            {
                extra_row(ui, p, (group, &picked.choice.picks), extra, card, r, own);
                if own.is_some() {
                    ui.indent(("outfit_studio_card_extra_rows", i), |ui| {
                        extra_copies(ui, p, group, card, swaps, picked, i)
                    });
                }
                return;
            }
            let label = match extra.label.trim() {
                "" => aurora_i18n::tr!("outfit-studio-card-row-option"),
                label => label,
            };
            let mut on = picked.choice.extras.get(i).is_some_and(Option::is_some);
            let resp = widgets::switch_labeled(ui, p, &mut on, label)
                .on_hover_text(aurora_i18n::tr!("outfit-studio-card-extra-tip", name = label.to_owned()));
            if resp.changed() {
                let own = on.then(|| {
                    let mut own = follow_main(group, &picked.choice.picks, extra, Vec::new(), false);
                    settle(card, &mut own, None);
                    own
                });
                if let Some(slot) = picked.choice.extras.get_mut(i) {
                    *slot = own;
                }
            }
            if !on {
                return;
            }
            ui.indent(("outfit_studio_card_extra_rows", i), |ui| {
                if let Some(Some(own)) = picked.choice.extras.get_mut(i) {
                    if !card.rows.is_empty() {
                        some_rows(ui, p, card, own, "extra", &shown);
                    } else if card.members.len() > 1 {
                        let names: Vec<&str> = card.members.iter().map(|m| view.name_ref(*m)).collect();
                        let short = distinct(&names);
                        ui.horizontal_wrapped(|ui| {
                            for (k, member) in card.members.iter().enumerate() {
                                let lit = picked.extra_members.get(i).copied().flatten() == Some(*member);
                                if widgets::filter_pill(ui, p, "", &pill_label(ui, "", &short[k]), lit)
                                    .on_hover_text(names[k])
                                    .clicked()
                                    && let Some(slot) = picked.extra_members.get_mut(i)
                                {
                                    *slot = Some(*member);
                                }
                            }
                        });
                    }
                }
                extra_copies(ui, p, group, card, swaps, picked, i);
            });
        });
    }
}

/// Extra `i` in the original, or in one of the user's own copies of it, once
/// there is one.
fn extra_copies(ui: &mut egui::Ui, p: &Palette, group: &Group, card: &Group, swaps: &[Swap], picked: &mut Picked, i: usize) {
    let own: Vec<(usize, &str)> = swaps
        .iter()
        .enumerate()
        .filter(|(_, swap)| swap.as_ref().is_some_and(|(at, _)| *at == i))
        .filter_map(|(v, _)| group.variations.get(v).map(|var| (v, var.label.as_str())))
        .collect();
    if own.is_empty() {
        return;
    }
    let mut options: Vec<(&str, Option<&str>)> = vec![(aurora_i18n::tr!("outfit-studio-card-copy-original"), None)];
    options.extend(own.iter().map(|(_, label)| (*label, None)));
    let current = picked
        .extra_copy
        .get(i)
        .copied()
        .flatten()
        .filter(|_| on_copy(group, swaps, picked, i));
    let lit = current.and_then(|v| own.iter().position(|(o, _)| *o == v)).map_or(0, |k| k + 1);
    if let Some(selected) = segmented_lines(ui, p, &options, Some(lit)) {
        let copy = selected.checked_sub(1).and_then(|k| own.get(k)).map(|(v, _)| *v);
        pick_copy(group, card, swaps, picked, i, copy);
    }
}

/// The HUDs to pick from when the product has several (a colour HUD and a
/// style HUD): one button each, lit while it goes on with the card. One HUD
/// alone goes on with the card without asking, and so does the one for the
/// version picked until a button is clicked.
fn huds(ui: &mut egui::Ui, p: &Palette, view: &View, group: &Group, picked: &mut Picked, body: &Body) {
    if group.huds.len() < 2 {
        return;
    }
    let on = huds_on(group, &picked.choice, body);
    ui.add_space(8.0);
    heading(ui, p, aurora_i18n::tr!("outfit-studio-card-huds"));
    let names: Vec<&str> = group.huds.iter().map(|h| view.name_ref(*h)).collect();
    let short = distinct(&names);
    ui.horizontal_wrapped(|ui| {
        for (k, hud) in group.huds.iter().enumerate() {
            let lit = on.contains(hud);
            let label = pill_label(ui, cards::HUD_ICON, &short[k]);
            let resp = widgets::filter_pill(ui, p, cards::HUD_ICON, &label, lit).on_hover_text(format!(
                "{}\n{}",
                names[k],
                aurora_i18n::tr!("outfit-studio-card-hud-tip")
            ));
            if resp.clicked() {
                picked.choice.huds.clone_from(&on);
                picked.choice.follow_huds = false;
                if lit {
                    picked.choice.huds.retain(|h| h != hud);
                } else {
                    picked.choice.huds.push(*hud);
                }
            }
        }
    });
}

/// "My versions": the maker's own, then the user's copies of the product's
/// pieces in its subfolders, by folder name, each with its colour dot, lit
/// while worn; a click wears it, a right-click does the rest
/// (`my_versions`). Last, a new one, where the pieces can be copied.
fn variations(ui: &mut egui::Ui, p: &Palette, view: &View, st: &mut State, group: &Group, picked: &Picked, swaps: &[Swap]) -> Option<Ask> {
    let shown: Vec<usize> = (0..group.variations.len())
        .filter(|v| swaps.get(*v).is_none_or(Option::is_none))
        .collect();
    let current = picked.current(group);
    let more = super::my_versions::can_make(view, group, current);
    if shown.is_empty() && !more {
        return None;
    }
    ui.add_space(8.0);
    heading(ui, p, aurora_i18n::tr!("outfit-studio-mine-title"));
    let mut ask = None;
    ui.horizontal_wrapped(|ui| {
        if !shown.is_empty() {
            let mut original = group.members.iter().chain(copies::of_main(group));
            let lit = original.any(|id| view.worn_set.contains(id));
            let known = !super::my_versions::originals(view, group, current).is_empty();
            let tip = if known {
                aurora_i18n::tr!("outfit-studio-mine-original-tip")
            } else {
                aurora_i18n::tr!("outfit-studio-card-wear-tip-missing")
            };
            let label = aurora_i18n::tr!("outfit-studio-card-copy-original");
            if widgets::filter_pill(ui, p, "", label, lit).on_hover_text(tip).clicked() && known {
                ask = Some(Ask::Original);
            }
        }
        for v in shown {
            let Some(var) = group.variations.get(v) else {
                continue;
            };
            // a dot takes the room of an icon
            let label = pill_label(ui, "folder-filled", &var.label);
            let (resp, opened) = super::my_versions::pill(ui, p, view, &mut st.mine, var, &label);
            if opened {
                ask = Some(Ask::Close);
            } else if resp.clicked() {
                ask = Some(Ask::Variation(v));
            }
        }
        if more
            && widgets::filter_pill(ui, p, "plus", aurora_i18n::tr!("outfit-studio-mine-make"), false)
                .on_hover_text(aurora_i18n::tr!("outfit-studio-mine-make-tip"))
                .clicked()
        {
            super::my_versions::open_from_panel(ui.ctx(), view, group, &picked.choice.picks, current);
            ask = Some(Ask::Close);
        }
    });
    ask
}

/// What the panel asked for, done: the picks worn as one change, what the
/// card wore that they leave out taken off with it (the other size, the
/// bangs turned off, a HUD let go); or exactly one of the user's copies, in
/// place of the version worn. A body picked where nothing settled it is
/// remembered for the store (`Change::StoreBody`). `card`: the product's
/// card; `group`: the one the panel shows (the card, or an extra's own).
#[allow(clippy::too_many_arguments)]
pub(super) fn act_on(
    view: &View,
    out: &mut Out,
    all: &[Group],
    card: &Group,
    group: &Group,
    alone: bool,
    picked: &Picked,
    body: &Body,
    label: String,
    ask: Ask,
) {
    let worn = view.worn_set;
    match ask {
        Ask::Close => {}
        Ask::Variation(v) => super::my_versions::wear_version(view, out, group, v, false),
        Ask::Original => {
            super::my_versions::wear_original(view, out, group, picked.current(group));
        }
        Ask::Wear => {
            let items = picked.items(view, group, body);
            if items.is_empty() {
                return;
            }
            let off = model::along::left_out(all, card, group, &items, worn, &view.data.by_hand);
            if !alone && !picked.open_body.is_empty() {
                let values: Option<Vec<&str>> = picked
                    .open_body
                    .iter()
                    .map(|r| {
                        let value = picked.choice.picks.get(*r).copied().flatten()?;
                        group.rows.get(*r)?.values.get(usize::from(value)).map(|s| s.trim())
                    })
                    .collect();
                if let Some(values) = values
                    && let Some(store) = model::variants::store_of(card, view.inv())
                {
                    let value = values.join(" ").trim().to_owned();
                    if !value.is_empty() {
                        out.edits.push(Edit::Variants(model::variants::Change::StoreBody(store, value)));
                    }
                }
            }
            wear(view, out, items, off, label, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::outfit_studio::variants::Variation;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn row(label: &str, kind: RowKind, values: &[&str]) -> Row {
        Row {
            label: label.to_owned(),
            kind,
            values: values.iter().map(|v| (*v).to_owned()).collect(),
        }
    }

    /// A made-up hair: sizes S and M, each with or without "Boobs", bangs,
    /// a crown worn alone too, two HUDs and an alpha.
    fn hair() -> Group {
        Group {
            members: vec![id(1), id(2), id(3)],
            title: Some("Lumen Hair".to_owned()),
            rows: vec![row("Size", RowKind::Size, &["S", "M"]), row("Boobs", RowKind::Choice, &["", "+"])],
            picks: vec![vec![0, 0], vec![1, 0], vec![1, 1]],
            extras: vec![
                Extra {
                    label: "Bangs".to_owned(),
                    on: true,
                    members: vec![id(10)],
                    ..Default::default()
                },
                Extra {
                    label: "Crown".to_owned(),
                    alone: true,
                    members: vec![id(20), id(21)],
                    rows: vec![row("Size", RowKind::Size, &["S", "M"])],
                    picks: vec![vec![0], vec![1]],
                    huds: vec![id(22)],
                    ..Default::default()
                },
            ],
            huds: vec![id(30), id(31)],
            alphas: vec![id(40)],
            variations: vec![Variation {
                folder: id(50),
                label: "Mine".to_owned(),
                items: vec![id(51)],
            }],
            copies: vec![(id(2), vec![id(60)])],
            ..Default::default()
        }
    }

    #[test]
    fn each_item_has_its_role_and_slot() {
        let g = hair();
        assert_eq!(role(&g, id(2)), Some(Role::Version(1)));
        assert_eq!(role(&g, id(60)), Some(Role::Copy(id(2))));
        assert_eq!(role(&g, id(10)), Some(Role::Extra(0)));
        assert_eq!(role(&g, id(22)), Some(Role::ExtraHud(1)));
        assert_eq!(role(&g, id(31)), Some(Role::Hud));
        assert_eq!(role(&g, id(40)), Some(Role::Alpha));
        assert_eq!(role(&g, id(51)), Some(Role::Variation(0)));
        assert_eq!(role(&g, id(99)), None);
        assert_eq!(slot(&g, Role::Extra(0)), Slot::Card);
        assert_eq!(slot(&g, Role::Extra(1)), Slot::Alone(1));
        assert_eq!(slot(&g, Role::Copy(id(2))), Slot::Card);
        assert_eq!(slot(&g, Role::Hud), Slot::Piece);
    }

    #[test]
    fn a_copy_of_what_goes_along_is_what_the_first_one_is() {
        let twice = Group {
            together: vec![(id(1), vec![id(5)])],
            copies: vec![
                (id(1), vec![id(60)]),
                (id(5), vec![id(65)]),
                (id(10), vec![id(61)]),
                (id(20), vec![id(62)]),
                (id(22), vec![id(63)]),
                (id(30), vec![id(80), id(81)]),
                (id(40), vec![id(82)]),
            ],
            ..hair()
        };
        for (copy, own, at) in [
            (60, Role::Copy(id(1)), Slot::Card),
            (65, Role::Together(id(1)), Slot::Card),
            (61, Role::Extra(0), Slot::Card),
            (62, Role::Extra(1), Slot::Alone(1)),
            (63, Role::ExtraHud(1), Slot::Piece),
            (81, Role::Hud, Slot::Piece),
            (82, Role::Alpha, Slot::Piece),
        ] {
            assert_eq!(role(&twice, id(copy)), Some(own), "{copy}");
            assert_eq!(slot(&twice, own), at, "{copy}");
        }
        // only the hair itself makes its card worn
        let on = |n: u128| worn(&twice, &[id(n)].into_iter().collect());
        assert!(on(1) && on(60) && on(65) && on(51));
        for other in [61, 62, 63, 80, 82] {
            assert!(!on(other), "{other}");
        }
        // the crown's own card holds its copies
        let crown = extra_card(&twice, &twice.extras[1]);
        assert_eq!(crown.copies, [(id(20), vec![id(62)]), (id(22), vec![id(63)])]);
        assert!(worn(&crown, &[id(62)].into_iter().collect()));
        assert!(extra_card(&hair(), &hair().extras[1]).copies.is_empty());
    }

    #[test]
    fn a_card_lists_each_of_its_items_once() {
        let mut g = hair();
        g.huds.push(id(1));
        let items = items_of(&g);
        assert_eq!(items.len(), 12);
        assert_eq!(items.iter().filter(|i| **i == id(1)).count(), 1);
    }

    #[test]
    fn tags_name_the_extras_then_alpha_and_hud() {
        let mut g = hair();
        g.extras.push(Extra {
            label: "bangs".to_owned(),
            ..Default::default()
        });
        assert_eq!(tags(&g, "Alpha", "HUD"), vec!["Bangs", "Crown", "Alpha", "HUD"]);
        assert!(tags(&Group::default(), "Alpha", "HUD").is_empty());
        // the copies of the only version count with it
        let ring = Group {
            members: vec![id(90)],
            copies: vec![(id(90), vec![id(91), id(92)])],
            ..Default::default()
        };
        let named = tags(&ring, "Alpha", "HUD");
        assert_eq!(named, vec![aurora_i18n::tr!("outfit-studio-card-copies", count = 3)]);
    }

    #[test]
    fn distinct_names_leave_out_what_they_share() {
        let names = ["Kestrel - Lumen - (S Head) (M Breast)", "Kestrel - Lumen - (L Head) (M Breast)"];
        assert_eq!(distinct(&names), vec!["(S Head) (M Breast)", "(L Head) (M Breast)"]);
        assert_eq!(
            distinct(&["Kestrel Lumen /BASIC [COLOR HUD]", "Kestrel Lumen /DELUXE [STYLE HUD]"]),
            vec!["BASIC [COLOR HUD]", "DELUXE [STYLE HUD]"]
        );
        // a name made only of the shared words stays whole
        assert_eq!(distinct(&["Lumen Hair", "Lumen Hair Bangs"]), vec!["Lumen Hair", "Bangs"]);
        assert_eq!(distinct(&["Lumen Hair"]), vec!["Lumen Hair"]);
    }

    #[test]
    fn a_version_is_described_by_its_values() {
        let g = hair();
        assert_eq!(describe(&g.rows, &g.picks, 0).as_deref(), Some("Size S"));
        assert_eq!(describe(&g.rows, &g.picks, 2).as_deref(), Some("Size M · Boobs +"));
        let body = vec![row("", RowKind::Body, &["Legacy", "Reborn"])];
        assert_eq!(describe(&body, &[vec![1]], 0).as_deref(), Some("Reborn"));
        assert_eq!(describe(&body, &[vec![1]], 3), None);
    }

    #[test]
    fn an_extra_follows_the_size_of_the_hair() {
        let g = hair();
        let crown = &g.extras[1];
        assert_eq!(follow_main(&g, &[Some(1), None], crown, Vec::new(), false), vec![Some(1)]);
        // its own pick stays unless the hair's size changed
        assert_eq!(follow_main(&g, &[Some(1), None], crown, vec![Some(0)], false), vec![Some(0)]);
        assert_eq!(follow_main(&g, &[Some(1), None], crown, vec![Some(0)], true), vec![Some(1)]);
        assert_eq!(follow_main(&g, &[None, None], crown, Vec::new(), true), vec![None]);
    }

    #[test]
    fn picks_settle_on_what_exists() {
        let g = hair();
        // S has no "+": picking S lets "+" go, and the only value left is taken
        let mut picks = vec![Some(0), Some(1)];
        settle(&g, &mut picks, Some(0));
        assert_eq!(picks, vec![Some(0), Some(0)]);
        // M has both: the second row stays to pick
        let mut picks = vec![Some(1), None];
        settle(&g, &mut picks, Some(0));
        assert_eq!(picks, vec![Some(1), None]);
        // "+" only exists in M
        let mut picks = vec![None, Some(1)];
        settle(&g, &mut picks, Some(1));
        assert_eq!(picks, vec![Some(1), Some(1)]);
    }

    #[test]
    fn presets_leave_the_hud_or_an_extra_out() {
        let mut choice = Choice {
            picks: vec![None],
            extras: vec![Some(Vec::new()), None],
            huds: vec![id(30)],
            ..Choice::default()
        };
        Preset::Without(0).apply(&mut choice);
        assert_eq!(choice.extras, vec![None, None]);
        Preset::NoHud.apply(&mut choice);
        assert!(choice.huds.is_empty());
    }

    #[test]
    fn row_names_are_the_users_words_and_the_makers_labels_stay() {
        for (label, own) in [
            ("Size", "outfit-studio-card-row-size"),
            ("Chest", "outfit-studio-card-row-chest"),
            ("Feet", "outfit-studio-card-row-feet"),
            ("Strength", "outfit-studio-card-row-strength"),
            ("Area", "outfit-studio-card-row-area"),
            ("Ears", "outfit-studio-card-row-ears"),
            ("Head", "outfit-studio-card-row-head"),
            ("Look", "outfit-studio-card-row-look"),
            ("Gender", "outfit-studio-card-row-gender"),
            ("Thighs", "outfit-studio-card-row-thighs"),
            ("Version", "outfit-studio-card-row-version"),
        ] {
            assert_eq!(
                row_label(&row(label, RowKind::Choice, &["a", "b"])),
                aurora_i18n::text(own),
                "{label}"
            );
        }
        assert_eq!(
            row_label(&row("", RowKind::Colour, &["Rose"])),
            aurora_i18n::text("outfit-studio-card-row-colour")
        );
        for label in ["Boobs", "Lace Trim", "FEET", "head"] {
            assert_eq!(row_label(&row(label, RowKind::Choice, &["a", "b"])), label, "the maker's own");
        }
        // the menu's names of the versions say the same words
        let rows = [row("Feet", RowKind::Choice, &["Flat", "High"])];
        assert_eq!(
            describe(&rows, &[vec![1]], 0),
            Some(format!("{} High", aurora_i18n::text("outfit-studio-card-row-feet")))
        );
    }

    #[test]
    fn the_plain_version_is_named_in_its_row() {
        let standard = aurora_i18n::text("outfit-studio-card-value-standard");
        for kind in [RowKind::Size, RowKind::Choice, RowKind::Pair, RowKind::Colour] {
            assert_eq!(value_label(kind, " "), standard);
        }
        assert_eq!(value_label(RowKind::Body, ""), aurora_i18n::text("outfit-studio-variant-any-body"));
        assert_eq!(value_label(RowKind::Choice, " PBR "), "PBR");
    }

    #[test]
    fn long_labels_are_cut_where_they_stop_fitting() {
        let at_most = |n: usize| move |text: &str| text.chars().count() <= n;
        assert_eq!(shorten("  Mine ", at_most(4)), "Mine");
        assert_eq!(shorten("Rose Garden", at_most(6)), "Rose…", "no space before the ellipsis");
        assert_eq!(shorten("Rose Garden", at_most(8)), "Rose Ga…");
        assert_eq!(shorten("ばらの庭", at_most(3)), "ばら…");
        assert_eq!(shorten("Rose", at_most(0)), "R…", "a letter at least");
        assert_eq!(shorten("R", at_most(0)), "R…");
        assert_eq!(shorten(" ", at_most(0)), "");
    }

    /// A waistband asks for its cut only: its colour is the hose's, unless it
    /// does not come in that one.
    #[test]
    fn an_extra_shows_no_row_for_the_colour_it_takes_from_the_piece() {
        let colours = |values: &[&str]| row("", RowKind::Colour, values);
        let cut = row("", RowKind::Choice, &["", "Scallop"]);
        let kit = Group {
            rows: vec![row("Style", RowKind::Choice, &["Full", "One Leg"]), colours(&["Black", "Red"])],
            ..Default::default()
        };
        let band = [cut.clone(), colours(&["Black", "Red"])];
        assert_eq!(own_rows(&kit, &[Some(0), Some(1)], &band, None), [0], "off");
        assert_eq!(own_rows(&kit, &[Some(0), Some(1)], &band, Some(&[Some(1), Some(1)])), [0]);
        assert_eq!(
            own_rows(&kit, &[Some(0), None], &band, Some(&[Some(1), None])),
            [0],
            "none picked yet"
        );
        let black = [cut, colours(&["Black", "Grey"])];
        assert_eq!(
            own_rows(&kit, &[Some(0), Some(1)], &black, Some(&[Some(1), None])),
            [0, 1],
            "it does not come in red"
        );
        assert_eq!(
            own_rows(&hair(), &[Some(0), None], &hair().extras[1].rows, None),
            [0],
            "a size stays a row"
        );
    }

    /// The user's own waistband stays on when the hose changes, and can be
    /// picked whatever colour the hose has; the original takes the hose's.
    #[test]
    fn an_own_copy_of_an_extra_keeps_its_colour() {
        let colours = || row("", RowKind::Colour, &["Black", "Red"]);
        let band = Extra {
            label: "Waistband".to_owned(),
            members: vec![id(10), id(11), id(12), id(13)],
            rows: vec![row("", RowKind::Choice, &["", "Scallop"]), colours()],
            picks: vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]],
            ..Default::default()
        };
        let kit = Group {
            members: vec![id(1), id(2), id(3), id(4)],
            rows: vec![row("Style", RowKind::Choice, &["Full", "One Leg"]), colours()],
            picks: vec![vec![0, 0], vec![0, 1], vec![1, 0], vec![1, 1]],
            extras: vec![band],
            ..Default::default()
        };
        let card = extra_card(&kit, &kit.extras[0]);
        // the user's copy of the plain red waistband
        let swaps = [Some((0, vec![(id(11), id(60))]))];
        let mut picked = Picked {
            choice: Choice {
                picks: vec![Some(0), Some(1)],
                extras: vec![Some(vec![Some(0), Some(1)])],
                ..Default::default()
            },
            member: None,
            extra_members: vec![None],
            copy: None,
            extra_copy: vec![Some(0)],
            open_body: Vec::new(),
            copies_open: false,
        };
        let change = |picked: &mut Picked, main: [u16; 2]| {
            let copied = [on_copy(&kit, &swaps, picked, 0)];
            picked.choice.picks = main.map(Some).to_vec();
            follow_all(&kit, std::slice::from_ref(&card), &swaps, &copied, picked);
        };
        assert!(on_copy(&kit, &swaps, &picked, 0));
        for hose in [[1, 1], [1, 0], [0, 0]] {
            change(&mut picked, hose);
            assert!(on_copy(&kit, &swaps, &picked, 0), "the own one stays: {hose:?}");
            assert_eq!(picked.choice.extras[0], Some(vec![Some(0), Some(1)]));
        }
        // the original is black, as the hose is
        pick_copy(&kit, &card, &swaps, &mut picked, 0, None);
        assert_eq!(picked.choice.extras[0], Some(vec![Some(0), Some(0)]));
        assert!(!on_copy(&kit, &swaps, &picked, 0));
        change(&mut picked, [0, 1]);
        assert_eq!(picked.choice.extras[0], Some(vec![Some(0), Some(1)]), "and follows it");
        // the own one from the scallop in black
        picked.choice.picks = vec![Some(0), Some(0)];
        picked.choice.extras[0] = Some(vec![Some(1), Some(0)]);
        pick_copy(&kit, &card, &swaps, &mut picked, 0, Some(0));
        assert!(on_copy(&kit, &swaps, &picked, 0));
        assert_eq!(picked.choice.extras[0], Some(vec![Some(0), Some(1)]));
        // a waistband whose colour is still open is none of them yet: a hose
        // in a colour it does not come in leaves its row to fill
        picked.choice.extras[0] = Some(vec![Some(0), None]);
        picked.choice.picks = vec![Some(0), None];
        assert!(!on_copy(&kit, &swaps, &picked, 0));
        pick_copy(&kit, &card, &swaps, &mut picked, 0, Some(0));
        assert_eq!(picked.choice.extras[0], Some(vec![Some(0), Some(1)]));
        // of a folder with one in each colour the hose's goes on
        let both = [Some((0, vec![(id(10), id(61)), (id(11), id(62))]))];
        picked.choice.picks = vec![Some(0), Some(0)];
        follow_all(&kit, std::slice::from_ref(&card), &both, &[true], &mut picked);
        assert_eq!(picked.choice.extras[0], Some(vec![Some(0), Some(0)]));
        assert!(on_copy(&kit, &both, &picked, 0));
        // a version picked without rows: the one that was copied
        let plain = Group {
            extras: vec![Extra {
                members: vec![id(20), id(21)],
                ..Default::default()
            }],
            ..Default::default()
        };
        let card = extra_card(&plain, &plain.extras[0]);
        let swaps = [Some((0, vec![(id(21), id(63))]))];
        picked.choice.extras = vec![Some(Vec::new())];
        picked.extra_copy = vec![None];
        pick_copy(&plain, &card, &swaps, &mut picked, 0, Some(0));
        assert_eq!(picked.extra_members, [Some(id(21))]);
        assert!(on_copy(&plain, &swaps, &picked, 0));
    }

    /// Whatever the maker wrote, a row stays inside the panel: its name in
    /// its column, its values on lines no wider than the room beside it.
    #[test]
    fn a_row_stays_inside_the_panel() {
        let long = "Extra long lace sleeves with every ribbon and bow the maker could think of";
        let wide = row(long, RowKind::Choice, &["S", long, "M", "L", "", "Another rather long value", "XL"]);
        let ctx = egui::Context::default();
        let p = crate::theme::Theme::default().palette();
        let mut picked = Some(1);
        let mut used = Rect::NOTHING;
        for _ in 0..2 {
            let _ = crate::ui::login::test_output(ctx.run_ui(egui::RawInput::default(), |ui| {
                let row = ui.scope(|ui| {
                    ui.set_max_width(PANEL_WIDTH);
                    value_row(ui, &p, &wide, &[], &mut picked)
                });
                assert!(!row.inner, "nothing was clicked");
                used = row.response.rect;
            }));
        }
        assert!(used.width() <= PANEL_WIDTH + 0.5, "{used:?}");
        assert!(used.height() > LINE_HEIGHT * 2.0, "several lines: {used:?}");
        assert_eq!(picked, Some(1));
    }
}
