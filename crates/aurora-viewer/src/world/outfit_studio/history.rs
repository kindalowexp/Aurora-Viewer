//! The history of worn states, Aurora's own: a list of moments, the oldest
//! first, and where in it the user is. Each moment keeps the whole outfit
//! and the change that led to it, so what is worn now is a row of the list
//! too. Going back or forward only moves the place in the list: no newer
//! moment is lost, and a new change made after going back is added at the
//! end, after the state it was made from, so that Undo always leads to what
//! was worn before it. Clearing keeps the step Undo would take apart, still
//! undoable until the next change.
//!
//! Two states are the same when they wear the same items: a piece on
//! another point is no other outfit. HUDs and alphas alone make no moment
//! (`Weight`), and what cannot be worn now (no longer in the inventory, an
//! object that never arrived) does not tell two states apart.
//!
//! The Studio's own changes are kept at once, as planned (`planned`): most
//! clothes are linked in the Current Outfit only when they arrive on the
//! avatar, seconds after the change. Once it has landed, the moment is
//! brought to what is really worn. Changes made elsewhere (the inventory, a
//! folder worn) are kept once the outfit has been still for a while
//! (`Recorder`).

use super::inventory::{item_info, original, outfit_contents, snapshot};
use super::{AT_CLOTHING, AT_OBJECT, Data, HISTORY_LEN, HistoryEntry, ItemInfo, WornItem, is_hud_point, wt};
use crate::world::appearance::{Action, is_bridge};
use crate::world::inventory::Inventory;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The state of the history a file was last brought up to: before 1, a
/// moment carried the name of the change made after it, not of the one that
/// led to it.
pub const HISTORY_VERSION: u32 = 1;

/// How long the outfit must be still before a change made outside the
/// Studio is kept as a moment: a folder worn comes on in many steps.
const STILL: Duration = Duration::from_secs(4);
/// The same for a change of the Studio's own, whose end is known (the wear
/// is acknowledged and its objects are on).
const LANDED: Duration = Duration::from_millis(1500);
/// How long after an outfit worn outside the Studio the pieces that still
/// come on belong to its moment: the attach queue waits up to 10 s for each
/// object.
const GATHER: Duration = Duration::from_secs(20);
/// The longest wait for the link of an object that is on the avatar
/// (`Recorder::unlinked`).
const LINKED: Duration = Duration::from_secs(30);

/// How much an item says about which outfit is worn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// Nothing: it cannot be worn now, or it is the viewer's bridge.
    Nothing,
    /// A HUD or an alpha layer: alone, it makes no moment.
    Side,
    /// A piece of the look.
    Look,
}

pub type Weigh<'a> = &'a dyn Fn(&WornItem) -> Weight;

/// The weight of a worn item; `missing` are the objects of the last wear
/// that never arrived.
pub fn weigh(inv: &Inventory, missing: &[Uuid], w: &WornItem) -> Weight {
    let Some(it) = inv.items.get(&w.item) else {
        return Weight::Nothing;
    };
    if missing.contains(&w.item) || is_bridge(inv, w.item) {
        return Weight::Nothing;
    }
    let kind = (it.flags & 0xff) as u8;
    let side = match it.asset_type {
        AT_CLOTHING => kind == wt::ALPHA,
        // the point it is worn on, else the one it was saved on
        AT_OBJECT => is_hud_point(if w.point == 0 { kind } else { w.point }),
        _ => false,
    };
    if side { Weight::Side } else { Weight::Look }
}

/// A step of Undo, Redo or of a click on a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// To this moment of the list.
    Row(usize),
    /// To the step kept apart when the list was cleared.
    Kept,
}

/// The items of `list` that `counts` keeps, as a set.
fn ids(list: &[WornItem], counts: impl Fn(&WornItem) -> bool) -> BTreeSet<Uuid> {
    list.iter().filter(|w| counts(w)).map(|w| w.item).collect()
}

/// The same items, whatever their points and layers.
pub fn same_state(a: &[WornItem], b: &[WornItem]) -> bool {
    ids(a, |_| true) == ids(b, |_| true)
}

/// The same items, leaving out what cannot be worn now.
fn exact(a: &[WornItem], b: &[WornItem], weigh: Weigh) -> bool {
    let counts = |w: &WornItem| weigh(w) != Weight::Nothing;
    ids(a, counts) == ids(b, counts)
}

/// The same look: HUDs and alphas may differ.
fn alike(a: &[WornItem], b: &[WornItem], weigh: Weigh) -> bool {
    let counts = |w: &WornItem| weigh(w) == Weight::Look;
    ids(a, counts) == ids(b, counts)
}

impl Data {
    /// The moment the user is at: worn now, or on its way.
    pub fn here(&self) -> Option<usize> {
        self.history_at.filter(|at| *at < self.history.len())
    }

    /// Whether `worn` is the look of the moment the user is at.
    pub fn wears(&self, worn: &[WornItem], weigh: Weigh) -> bool {
        self.here().is_some_and(|at| alike(&self.history[at].items, worn, weigh))
    }

    /// The state a step leads to.
    pub fn moment(&self, step: Step) -> Option<&HistoryEntry> {
        match step {
            Step::Row(index) => self.history.get(index),
            Step::Kept => self.history_kept.as_ref(),
        }
    }

    /// Adds a moment at the end and goes there, unless it is the newest one
    /// again.
    pub fn push_history(&mut self, entry: HistoryEntry) {
        self.add_moment(entry);
        self.trim_history();
    }

    /// `push_history` before the list is cut, so that the rows keep their
    /// numbers through a step.
    fn add_moment(&mut self, entry: HistoryEntry) {
        if entry.items.is_empty() {
            return;
        }
        if self.history.last().is_none_or(|last| !same_state(&last.items, &entry.items)) {
            self.history.push(entry);
        }
        self.history_at = self.history.len().checked_sub(1);
    }

    /// Goes to a new state. From the middle of the list, the state it was
    /// made from is added again first: the row before a moment is always
    /// what was worn before it. A change that leads to the very next moment
    /// (a step forward made by hand) goes there instead.
    fn step_to(&mut self, entry: HistoryEntry) {
        if entry.items.is_empty() {
            return;
        }
        if let Some(at) = self.here().filter(|at| at + 1 < self.history.len()) {
            if same_state(&self.history[at].items, &entry.items) {
                return;
            }
            if same_state(&self.history[at + 1].items, &entry.items) {
                self.history_at = Some(at + 1);
                return;
            }
            let again = HistoryEntry {
                at: entry.at,
                label: String::new(),
                items: self.history[at].items.clone(),
            };
            self.add_moment(again);
        }
        self.add_moment(entry);
    }

    /// The state being left (`left`, what is worn) gets its moment: the one
    /// the user is at when it is that look, else a new one.
    fn leave(&mut self, left: HistoryEntry, weigh: Weigh) {
        if left.items.is_empty() {
            return;
        }
        let last = self.history.len().checked_sub(1);
        match self.here().or(last) {
            Some(at) if alike(&self.history[at].items, &left.items, weigh) => {
                self.history_at = Some(at);
                self.refresh_moment(at, &left.items, weigh);
            }
            _ => self.step_to(left),
        }
    }

    /// Brings a moment to what is worn: its points, its HUDs and alphas.
    /// What cannot be worn now stays in it, for when it can again.
    fn refresh_moment(&mut self, index: usize, worn: &[WornItem], weigh: Weigh) {
        let Some(entry) = self.history.get_mut(index) else {
            return;
        };
        let old = std::mem::take(&mut entry.items);
        let point = |item: Uuid| old.iter().find(|w| w.item == item).map_or(0, |w| w.point);
        let mut items: Vec<WornItem> = worn
            .iter()
            .map(|w| WornItem {
                // an object not on its point yet keeps the one it is known by
                point: if w.point == 0 { point(w.item) } else { w.point },
                ..w.clone()
            })
            .collect();
        let on: HashSet<Uuid> = worn.iter().map(|w| w.item).collect();
        items.extend(old.iter().filter(|w| !on.contains(&w.item) && weigh(w) == Weight::Nothing).cloned());
        entry.items = items;
    }

    /// A change: from `before`, what was worn (`None` when the moment the
    /// user is at already says it), to `after`, its moment named by the
    /// change. The step kept apart by a clear ends here.
    pub fn history_change(&mut self, before: Option<HistoryEntry>, after: Option<HistoryEntry>, weigh: Weigh) {
        self.history_kept = None;
        if let Some(before) = before {
            self.leave(before, weigh);
        }
        if let Some(after) = after {
            self.step_to(after);
        }
        self.trim_history();
    }

    /// The first look at what is worn: the user is at the moment that wears
    /// it, else at a new one.
    fn history_first(&mut self, seen: HistoryEntry, weigh: Weigh) {
        self.leave(seen, weigh);
        self.trim_history();
    }

    /// Goes to a moment of the list, or back to the step kept apart, which
    /// joins the list again; `left` is what was worn (`None` when the moment
    /// the user is at already says it).
    pub fn history_go(&mut self, to: Step, left: Option<HistoryEntry>, weigh: Weigh) {
        let target = match to {
            Step::Row(index) => index,
            Step::Kept => {
                let Some(kept) = self.history_kept.take() else {
                    return;
                };
                self.history.insert(0, kept);
                self.history_at = self.history_at.map(|at| at + 1);
                0
            }
        };
        if target >= self.history.len() {
            return;
        }
        // rows are only added here, so `target` still names its own; the
        // list is cut once the user is there
        if let Some(left) = left {
            self.leave(left, weigh);
        }
        self.history_at = Some(target);
        self.trim_history();
    }

    /// The outfit has come to rest after a step or a change of the Studio's:
    /// true when it is what the moment the user is at says. A `change` that
    /// led to another moment's outfit instead (nothing came of it) leaves the
    /// user there, and the moment it had just added goes. Else the moment is
    /// brought to what is worn when `amend`.
    pub fn history_landed(&mut self, worn: &[WornItem], change: bool, amend: bool, weigh: Weigh) -> bool {
        let Some(here) = self.here() else {
            return false;
        };
        if exact(&self.history[here].items, worn, weigh) {
            self.refresh_moment(here, worn, weigh);
            return true;
        }
        let other = (0..self.history.len())
            .rev()
            .find(|i| change && *i != here && exact(&self.history[*i].items, worn, weigh));
        if let Some(other) = other {
            if here + 1 == self.history.len() {
                self.history.pop();
            }
            self.history_at = Some(other);
            return true;
        }
        if amend {
            self.refresh_moment(here, worn, weigh);
            self.join_twins(here);
            if let Some(before) = here.checked_sub(1) {
                self.join_twins(before);
            }
        }
        false
    }

    /// Makes one of the moment `index` and the next when they are the same
    /// state; the older one keeps its name and its age.
    fn join_twins(&mut self, index: usize) {
        let twins = self
            .history
            .get(index)
            .zip(self.history.get(index + 1))
            .is_some_and(|(a, b)| same_state(&a.items, &b.items));
        if twins {
            self.history.remove(index + 1);
            self.history_at = self.history_at.map(|at| if at > index { at - 1 } else { at });
        }
    }

    /// Where Undo leads. `drifted`: what is worn is no longer the moment the
    /// user is at (a change made outside the Studio, not kept yet), so Undo
    /// leads back to it.
    pub fn undo_step(&self, drifted: bool) -> Option<Step> {
        match self.here() {
            Some(at) if drifted => Some(Step::Row(at)),
            Some(at) if at > 0 => Some(Step::Row(at - 1)),
            _ => self.history_kept.is_some().then_some(Step::Kept),
        }
    }

    /// Where Redo leads: the next moment, unless something else is worn.
    pub fn redo_step(&self, drifted: bool) -> Option<Step> {
        self.here()
            .filter(|at| !drifted && at + 1 < self.history.len())
            .map(|at| Step::Row(at + 1))
    }

    /// Empties the list; the state `undo` leads to is kept apart, so that
    /// Undo still takes the last change back.
    pub fn clear_history(&mut self, undo: Option<Step>) {
        if let Some(kept) = undo.and_then(|step| self.moment(step)).cloned() {
            self.history_kept = Some(kept);
        }
        self.history.clear();
        self.history_at = None;
    }

    /// Removes one moment. Its neighbours that become the same state in a
    /// row are made one.
    pub fn forget_moment(&mut self, index: usize) {
        if index >= self.history.len() {
            return;
        }
        self.history.remove(index);
        self.history_at = self
            .history_at
            .and_then(|at| if at >= index { at.checked_sub(1) } else { Some(at) });
        if let Some(before) = index.checked_sub(1) {
            self.join_twins(before);
        }
    }

    /// Drops the oldest moments past `HISTORY_LEN`, never the one the user
    /// is at.
    fn trim_history(&mut self) {
        while self.history.len() > HISTORY_LEN {
            let oldest = usize::from(self.history_at == Some(0));
            self.history.remove(oldest);
            self.history_at = self.history_at.map(|at| if at > oldest { at - 1 } else { at });
        }
    }

    /// Brings the history of a file within the limits, and an older file's
    /// names to the moments their change led to.
    pub(super) fn sanitize_history(&mut self) {
        if self.history_version < HISTORY_VERSION {
            let mut led = String::new();
            for entry in &mut self.history {
                std::mem::swap(&mut led, &mut entry.label);
            }
            self.history_version = HISTORY_VERSION;
        }
        if self.history.iter().any(|h| h.items.is_empty()) {
            self.history.retain(|h| !h.items.is_empty());
            self.history_at = None;
        }
        self.history_at = self.here();
        if self.history_kept.as_ref().is_some_and(|h| h.items.is_empty()) {
            self.history_kept = None;
        }
        self.trim_history();
    }
}

/// The worn state an outfit change leads to from `worn`, as far as it can be
/// told before it is worn; `None` for a change the Studio does not make
/// itself. A body part replaces its type, everything else goes on beside.
pub fn planned(inv: &Inventory, worn: &[WornItem], action: &Action) -> Option<Vec<WornItem>> {
    let mut out = worn.to_vec();
    match action {
        Action::Force { remove, wear } => {
            if wear.iter().any(|w| w.replace) {
                return None;
            }
            let off: HashSet<Uuid> = remove.iter().filter_map(|id| original(inv, *id)).collect();
            out.retain(|w| !off.contains(&w.item));
            for w in wear {
                put_on(inv, &mut out, original(inv, w.item)?, w.point);
            }
        }
        Action::Wear(folder, append) => {
            let pieces = outfit_contents(inv, *folder);
            if pieces.is_empty() {
                return None;
            }
            if !append {
                // an avatar keeps the body parts the outfit has none of
                // (`put_on` swaps the others)
                out.retain(|w| pieces.contains(&w.item) || is_bridge(inv, w.item) || kind(inv, w.item).is_some_and(|(part, _)| part));
            }
            for id in pieces {
                put_on(inv, &mut out, id, 0);
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Whether an item is a body part, and the wearable type of one that is a
/// layer or a body part.
fn kind(inv: &Inventory, id: Uuid) -> Option<(bool, Option<u8>)> {
    let it = item_info(inv, id)?;
    Some((it.is_bodypart(), it.wearable_type()))
}

fn put_on(inv: &Inventory, out: &mut Vec<WornItem>, item: Uuid, point: u8) {
    let Some((part, kind_on)) = kind(inv, item) else {
        return;
    };
    if out.iter().any(|w| w.item == item) {
        return;
    }
    if part {
        out.retain(|w| kind(inv, w.item) != Some((true, kind_on)));
    }
    let layer = match kind_on {
        Some(_) if !part => out.iter().filter(|w| kind(inv, w.item) == Some((false, kind_on))).count(),
        _ => 0,
    };
    out.push(WornItem {
        item,
        point,
        layer: u8::try_from(layer).unwrap_or(u8::MAX),
    });
}

/// The pieces of `pieces` that can go on beside what is worn, taking nothing
/// off: not those worn already or no longer in the inventory, nor a body
/// part or a second physics layer, which only ever replace one.
pub fn beside(pieces: &[Uuid], worn: &[WornItem], info: impl Fn(Uuid) -> Option<ItemInfo>) -> Vec<Uuid> {
    let on: HashSet<Uuid> = worn.iter().map(|w| w.item).collect();
    let physics = |it: &ItemInfo| it.is_clothing() && it.flags_type == wt::PHYSICS;
    let mut bounces = worn.iter().filter_map(|w| info(w.item)).any(|it| physics(&it));
    let mut out: Vec<Uuid> = Vec::new();
    for id in pieces {
        let Some(it) = info(*id).filter(|it| !it.is_bodypart()) else {
            continue;
        };
        if on.contains(id) || out.contains(id) || (physics(&it) && bounces) {
            continue;
        }
        bounces |= physics(&it);
        out.push(*id);
    }
    out
}

/// What is worn when the recorder is told of something.
#[derive(Clone, Copy)]
pub struct Seen<'a> {
    pub worn: &'a [WornItem],
    pub at: i64,
    pub weigh: Weigh<'a>,
}

impl Seen<'_> {
    fn entry(&self, label: &str) -> HistoryEntry {
        snapshot(self.worn, label, self.at)
    }
}

/// A change of the Studio's own that has not landed yet.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Own {
    /// Its moment is in the list, as planned.
    Change,
    /// What it leads to could not be told: its moment, with this name, is
    /// added once it has landed.
    Unplanned(String),
    /// A step to a moment of the list.
    Step,
}

/// Follows what is worn and keeps the history: the Studio's changes as they
/// are asked for, everything else once the outfit has been still.
#[derive(Default)]
pub struct Recorder {
    /// When the worn items last changed, or a change was asked for; none
    /// once that is settled.
    moved: Option<Instant>,
    /// The worn items when they last came to rest; none before the first
    /// look after login.
    still: Option<Vec<WornItem>>,
    own: Option<Own>,
    /// The pieces the Studio's last change asked for: one that comes on late
    /// belongs to its moment.
    expected: HashSet<Uuid>,
    /// When an outfit worn outside the Studio last came on (`GATHER`).
    outside: Option<Instant>,
    /// The moment a step to it did not quite reach: brought to what can be
    /// worn if the next step to it falls short too, so that Undo gets past
    /// it.
    short: Option<usize>,
    /// When the Studio's last change was asked for.
    asked: Option<Instant>,
}

impl Recorder {
    /// The worn items changed.
    pub fn moved(&mut self, now: Instant) {
        self.moved = Some(now);
    }

    /// A change of the Studio's own has not landed yet: what is worn is on
    /// its way to the moment the user is at.
    pub fn on_way(&self) -> bool {
        self.own.is_some()
    }

    /// Nothing was looked at yet since login.
    pub fn first(&self) -> bool {
        self.still.is_none()
    }

    /// An object the Studio's own change asked for is on the avatar
    /// (`points`) and not in the Current Outfit yet (`linked`): the viewer
    /// links it a moment after it arrives, and until then the worn items do
    /// not tell it. Counts as a wear on its way for `due`, for a while
    /// (`LINKED`), so that the change is not taken for one that came to
    /// nothing.
    pub fn unlinked(&self, linked: &HashSet<Uuid>, points: &HashMap<Uuid, u8>, now: Instant) -> bool {
        self.on_way()
            && self.asked.is_some_and(|at| now.saturating_duration_since(at) < LINKED)
            && self.expected.iter().any(|id| points.contains_key(id) && !linked.contains(id))
    }

    /// Whether the outfit has been still long enough to be looked at
    /// (`settle`); `busy` (a wear on its way) starts the wait again.
    pub fn due(&mut self, busy: bool, now: Instant) -> bool {
        let Some(moved) = self.moved else {
            return false;
        };
        if busy {
            self.moved = Some(now);
            return false;
        }
        let wait = if self.on_way() { LANDED } else { STILL };
        now.saturating_duration_since(moved) >= wait
    }

    /// The Studio wears `action`, called `label`: its moment is kept at
    /// once, as planned.
    pub fn change(&mut self, d: &mut Data, inv: &Inventory, seen: Seen, action: &Action, label: &str, now: Instant) {
        // while the last change is on its way, what it leads to is the start
        // of this one, not the half of it that is worn
        let on_way = d.here().filter(|_| self.on_way());
        let from: &[WornItem] = on_way.map_or(seen.worn, |at| d.history[at].items.as_slice());
        let after = planned(inv, from, action);
        let before = on_way.is_none().then(|| seen.entry(""));
        self.short = None;
        match after {
            Some(after) => {
                let entry = snapshot(&after, label, seen.at);
                d.history_change(before, Some(entry), seen.weigh);
                self.asked(after, seen.worn, Own::Change, now);
            }
            None => {
                d.history_change(before, None, seen.weigh);
                self.asked(seen.worn.to_vec(), seen.worn, Own::Unplanned(label.to_owned()), now);
            }
        }
    }

    /// The Studio wears a moment again.
    pub fn back(&mut self, d: &mut Data, seen: Seen, to: Step, now: Instant) {
        // tried again: what is worn is the first try's
        let again = matches!(to, Step::Row(index) if self.short == Some(index));
        let left = (!again && !self.on_way()).then(|| seen.entry(""));
        d.history_go(to, left, seen.weigh);
        let after = d.here().map(|at| d.history[at].items.clone()).unwrap_or_default();
        if self.short != d.here() {
            self.short = None;
        }
        self.asked(after, seen.worn, Own::Step, now);
    }

    fn asked(&mut self, after: Vec<WornItem>, worn: &[WornItem], own: Own, now: Instant) {
        let on: HashSet<Uuid> = worn.iter().map(|w| w.item).collect();
        self.expected = after.iter().map(|w| w.item).filter(|id| !on.contains(id)).collect();
        self.still = Some(after);
        self.own = Some(own);
        self.outside = None;
        self.moved = Some(now);
        self.asked = Some(now);
    }

    /// The outfit has come to rest (`due`): the Studio's own change is
    /// checked against it, any other change gets its moment.
    pub fn settle(&mut self, d: &mut Data, seen: Seen, now: Instant) {
        self.moved = None;
        if seen.worn.is_empty() {
            // nothing read yet: an avatar always wears its body parts
            return;
        }
        match (self.own.take(), self.still.take()) {
            (Some(Own::Unplanned(label)), _) => d.history_change(None, Some(seen.entry(&label)), seen.weigh),
            (Some(own), _) => {
                let change = own == Own::Change;
                let here = d.here();
                let amend = change || (here.is_some() && self.short == here);
                let landed = d.history_landed(seen.worn, change, amend, seen.weigh);
                self.short = here.filter(|_| !landed && !amend);
            }
            (None, None) => d.history_first(seen.entry(""), seen.weigh),
            (None, Some(still)) => self.outside(d, seen, &still, now),
        }
        self.still = Some(seen.worn.to_vec());
    }

    /// A change made outside the Studio, from `still`.
    fn outside(&mut self, d: &mut Data, seen: Seen, still: &[WornItem], now: Instant) {
        if d.wears(seen.worn, seen.weigh) {
            // HUDs and alphas at most
            if let Some(at) = d.here() {
                d.refresh_moment(at, seen.worn, seen.weigh);
            }
            return;
        }
        if alike(still, seen.worn, seen.weigh) {
            return;
        }
        let look = |w: &WornItem| (seen.weigh)(w) == Weight::Look;
        let (then, on) = (ids(still, look), ids(seen.worn, look));
        let came: Vec<&Uuid> = on.difference(&then).collect();
        let only_came = then.is_subset(&on);
        let gathering = self.outside.is_some_and(|at| now.saturating_duration_since(at) < GATHER);
        let late = gathering || came.iter().all(|id| self.expected.contains(*id));
        if only_came && late && d.wears(still, seen.weigh) {
            if let Some(at) = d.here() {
                d.refresh_moment(at, seen.worn, seen.weigh);
            }
            self.outside = self.outside.filter(|_| gathering).map(|_| now);
            return;
        }
        let before = snapshot(still, "", seen.at);
        d.history_change(Some(before), Some(seen.entry("")), seen.weigh);
        self.short = None;
        // one piece put on by hand is a change of its own; an outfit's
        // pieces go on arriving
        self.outside = (!only_came || came.len() > 1).then_some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// Items 1 to 99 are pieces of the look, 100 to 199 HUDs and alphas,
    /// 200 on cannot be worn now.
    fn by_number(w: &WornItem) -> Weight {
        match w.item.as_u128() {
            0..=99 => Weight::Look,
            100..=199 => Weight::Side,
            _ => Weight::Nothing,
        }
    }

    fn worn(list: &[u128]) -> Vec<WornItem> {
        list.iter()
            .map(|n| WornItem {
                item: id(*n),
                ..WornItem::default()
            })
            .collect()
    }

    fn state(list: &[u128], label: &str) -> HistoryEntry {
        HistoryEntry {
            at: 0,
            label: label.into(),
            items: worn(list),
        }
    }

    /// The moments as their items' numbers.
    fn rows(d: &Data) -> Vec<Vec<u128>> {
        d.history
            .iter()
            .map(|h| h.items.iter().map(|w| w.item.as_u128()).collect())
            .collect()
    }

    /// Body 1, then a corset 2, then boots 3; the user at the boots.
    fn three() -> Data {
        let mut d = Data::default();
        d.history_change(Some(state(&[1], "")), Some(state(&[1, 2], "Corset")), &by_number);
        d.history_change(Some(state(&[1, 2], "")), Some(state(&[1, 2, 3], "Boots")), &by_number);
        d
    }

    fn seen(list: &[WornItem]) -> Seen<'_> {
        Seen {
            worn: list,
            at: 0,
            weigh: &by_number,
        }
    }

    #[test]
    fn each_moment_is_named_by_the_change_that_led_to_it() {
        let d = three();
        assert_eq!(rows(&d), vec![vec![1], vec![1, 2], vec![1, 2, 3]]);
        let labels: Vec<&str> = d.history.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(labels, ["", "Corset", "Boots"]);
        assert_eq!(d.here(), Some(2));
        assert!(d.wears(&worn(&[1, 2, 3, 100]), &by_number), "a HUD more is the same look");
        assert!(!d.wears(&worn(&[1, 2]), &by_number));
    }

    #[test]
    fn going_back_and_forth_loses_and_adds_nothing() {
        let mut d = three();
        let before = rows(&d);
        assert_eq!(d.undo_step(false), Some(Step::Row(1)));
        assert_eq!(d.redo_step(false), None);
        d.history_go(Step::Row(1), Some(state(&[1, 2, 3], "")), &by_number);
        d.history_go(Step::Row(0), Some(state(&[1, 2], "")), &by_number);
        assert_eq!(d.here(), Some(0));
        assert_eq!(d.undo_step(false), None);
        assert_eq!(d.redo_step(false), Some(Step::Row(1)));
        d.history_go(Step::Row(2), Some(state(&[1], "")), &by_number);
        assert_eq!(d.here(), Some(2));
        assert_eq!(rows(&d), before);
        assert_eq!(d.history[2].label, "Boots", "a moment keeps its name");
    }

    #[test]
    fn a_change_after_going_back_is_added_after_the_state_it_was_made_from() {
        let mut d = three();
        d.history_go(Step::Row(0), Some(state(&[1, 2, 3], "")), &by_number);
        d.history_change(Some(state(&[1], "")), Some(state(&[1, 9], "Dress")), &by_number);
        assert_eq!(rows(&d), vec![vec![1], vec![1, 2], vec![1, 2, 3], vec![1], vec![1, 9]]);
        assert_eq!(d.here(), Some(4));
        let undo = d.undo_step(false).and_then(|s| d.moment(s)).map(|h| h.items.clone());
        assert_eq!(undo, Some(worn(&[1])), "Undo leads to what was worn before the dress");
    }

    #[test]
    fn a_step_forward_made_by_hand_adds_nothing() {
        let mut d = three();
        d.history_go(Step::Row(0), Some(state(&[1, 2, 3], "")), &by_number);
        d.history_change(Some(state(&[1], "")), Some(state(&[1, 2], "Corset")), &by_number);
        assert_eq!(d.history.len(), 3);
        assert_eq!(d.here(), Some(1));
        assert_eq!(d.redo_step(false), Some(Step::Row(2)));
    }

    #[test]
    fn a_state_nobody_kept_is_kept_when_it_is_left() {
        let mut d = three();
        // boots taken off and a hat put on outside the Studio
        d.history_go(Step::Row(0), Some(state(&[1, 2, 7], "")), &by_number);
        assert_eq!(rows(&d).last(), Some(&vec![1, 2, 7]));
        assert_eq!(d.here(), Some(0));
        // and Undo leads back to the moment the outfit drifted from
        assert_eq!(three().undo_step(true), Some(Step::Row(2)));
        assert_eq!(three().redo_step(true), None);
    }

    #[test]
    fn a_clear_leaves_the_last_step_undoable() {
        let mut d = three();
        d.clear_history(d.undo_step(false));
        assert!(d.history.is_empty());
        assert_eq!(d.here(), None);
        assert_eq!(d.undo_step(false), Some(Step::Kept));
        assert_eq!(d.moment(Step::Kept).map(|h| h.items.clone()), Some(worn(&[1, 2])));
        d.history_go(Step::Kept, Some(state(&[1, 2, 3], "")), &by_number);
        assert_eq!(rows(&d), vec![vec![1, 2], vec![1, 2, 3]]);
        assert_eq!(d.here(), Some(0));
        assert_eq!(d.undo_step(false), None);
        assert_eq!(d.redo_step(false), Some(Step::Row(1)), "and it can be done again");
    }

    #[test]
    fn a_second_clear_keeps_the_step_and_a_new_change_ends_it() {
        let mut d = three();
        d.clear_history(d.undo_step(false));
        d.clear_history(None);
        assert_eq!(d.undo_step(false), Some(Step::Kept));
        d.history_change(Some(state(&[1, 2, 3], "")), Some(state(&[1, 2, 3, 4], "Hat")), &by_number);
        assert_eq!(rows(&d), vec![vec![1, 2, 3], vec![1, 2, 3, 4]]);
        assert_eq!(d.undo_step(false), Some(Step::Row(0)));
        assert_eq!(d.history_kept, None);
    }

    #[test]
    fn a_removed_moment_leaves_the_place_in_the_list() {
        let mut d = three();
        d.forget_moment(0);
        assert_eq!((d.history.len(), d.here()), (2, Some(1)));
        d.forget_moment(1);
        assert_eq!((d.history.len(), d.here()), (1, Some(0)), "Undo leads to the one before");
        d.forget_moment(0);
        assert_eq!((d.history.len(), d.here()), (0, None));
        d.forget_moment(5);
        // the corset put on and taken off again: without the moment between,
        // the two others are one
        let mut d = Data::default();
        d.history_change(Some(state(&[1], "")), Some(state(&[1, 2], "Corset")), &by_number);
        d.history_change(None, Some(state(&[1], "Corset")), &by_number);
        d.forget_moment(1);
        assert_eq!((rows(&d), d.here()), (vec![vec![1]], Some(0)));
    }

    #[test]
    fn the_list_is_cut_at_its_length_but_never_where_the_user_is() {
        let mut d = Data::default();
        for n in 1..=HISTORY_LEN as u128 {
            d.push_history(state(&[n], ""));
        }
        d.history_go(Step::Row(0), Some(state(&[HISTORY_LEN as u128], "")), &by_number);
        assert_eq!(d.here(), Some(0));
        // something else is worn when a row is clicked: it is added
        d.history_go(Step::Row(1), Some(state(&[77], "")), &by_number);
        assert_eq!(d.history.len(), HISTORY_LEN);
        let here = d.here().map(|at| d.history[at].items.clone());
        assert_eq!(here, Some(worn(&[2])), "the row clicked, whatever was cut");
    }

    #[test]
    fn an_older_file_gets_its_names_on_the_moments_they_led_to() {
        let mut d = Data {
            history: vec![state(&[1], "Corset"), state(&[], "Nothing"), state(&[1, 2], "Boots")],
            history_version: 0,
            ..Data::default()
        };
        d.sanitize();
        let labels: Vec<&str> = d.history.iter().map(|h| h.label.as_str()).collect();
        assert_eq!(labels, ["", "Nothing"], "each name one moment later");
        assert_eq!(d.here(), None);
        assert_eq!(d.history_version, HISTORY_VERSION);
        let again = d.clone();
        d.sanitize();
        assert_eq!(d, again, "once only");
        d.history_at = Some(9);
        d.sanitize();
        assert_eq!(d.history_at, None);
    }

    #[test]
    fn what_landed_corrects_the_planned_moment() {
        // an object never arrived
        let mut d = three();
        assert!(!d.history_landed(&worn(&[1, 3]), true, true, &by_number));
        assert_eq!(rows(&d).last(), Some(&vec![1, 3]));
        // nothing came of the change: its moment goes
        let mut d = three();
        assert!(d.history_landed(&worn(&[1, 2]), true, true, &by_number));
        assert_eq!((d.history.len(), d.here()), (2, Some(1)));
        // as planned: the points are read, the piece that is gone stays
        let mut d = Data::default();
        d.push_history(state(&[1, 2, 200], "Corset"));
        let mut on = worn(&[1, 2]);
        on[1].point = 9;
        assert!(d.history_landed(&on, true, true, &by_number));
        assert_eq!(d.history[0].items[1].point, 9);
        assert_eq!(rows(&d), vec![vec![1, 2, 200]]);
    }

    #[test]
    fn a_wait_starts_again_while_a_wear_is_on_its_way() {
        let start = Instant::now();
        let mut r = Recorder::default();
        assert!(!r.due(false, start), "nothing moved");
        r.moved(start);
        assert!(!r.due(true, start + STILL), "busy");
        assert!(!r.due(false, start + STILL + STILL / 2));
        assert!(r.due(false, start + STILL + STILL));
    }

    #[test]
    fn the_first_look_only_marks_where_the_user_is() {
        let mut d = three();
        d.history_at = None;
        let on = worn(&[1, 2, 3, 100]);
        let mut r = Recorder::default();
        r.settle(&mut d, seen(&on), Instant::now());
        assert_eq!((d.history.len(), d.here()), (3, Some(2)));
        assert!(!r.first());
        // dressed elsewhere since
        let on = worn(&[1, 5]);
        let mut r = Recorder::default();
        r.settle(&mut d, seen(&on), Instant::now());
        assert_eq!((d.history.len(), d.here()), (4, Some(3)));
    }

    #[test]
    fn a_change_made_elsewhere_gets_one_moment_and_huds_none() {
        let start = Instant::now();
        let mut d = three();
        let mut r = Recorder::default();
        r.settle(&mut d, seen(&worn(&[1, 2, 3])), start);
        r.settle(&mut d, seen(&worn(&[1, 2, 3, 100, 101])), start);
        assert_eq!(d.history.len(), 3, "HUDs alone");
        assert_eq!(d.history[2].items.len(), 5, "but the moment knows them");
        // an outfit worn from its folder, its pieces arriving in steps
        r.settle(&mut d, seen(&worn(&[1, 10])), start);
        r.settle(&mut d, seen(&worn(&[1, 10, 11])), start + GATHER / 2);
        r.settle(&mut d, seen(&worn(&[1, 10, 11, 12])), start + GATHER);
        assert_eq!(rows(&d).split_off(3), vec![vec![1, 10, 11, 12]]);
        // much later, a hat
        r.settle(&mut d, seen(&worn(&[1, 10, 11, 12, 13])), start + GATHER * 3);
        assert_eq!((d.history.len(), d.here()), (5, Some(4)));
    }

    #[test]
    fn two_pieces_put_on_one_after_the_other_are_two_moments() {
        let start = Instant::now();
        let mut d = Data::default();
        let mut r = Recorder::default();
        r.settle(&mut d, seen(&worn(&[1])), start);
        r.settle(&mut d, seen(&worn(&[1, 2])), start + STILL);
        r.settle(&mut d, seen(&worn(&[1, 2, 3])), start + STILL * 2);
        assert_eq!(rows(&d), vec![vec![1], vec![1, 2], vec![1, 2, 3]]);
    }

    #[test]
    fn a_step_that_falls_short_twice_gives_way() {
        let now = Instant::now();
        let mut d = three();
        let mut r = Recorder::default();
        // a lock puts 4 on and keeps it there
        let locked = worn(&[1, 2, 4]);
        r.back(&mut d, seen(&worn(&[1, 2, 3])), Step::Row(1), now);
        assert!(r.on_way());
        r.settle(&mut d, seen(&locked), now);
        assert!(!r.on_way());
        assert_eq!(rows(&d), rows(&three()), "kept the first time");
        assert!(!d.wears(&locked, &by_number));
        assert_eq!(d.undo_step(true), Some(Step::Row(1)), "tried again");
        r.back(&mut d, seen(&locked), Step::Row(1), now);
        r.settle(&mut d, seen(&locked), now);
        assert_eq!(rows(&d), vec![vec![1], vec![1, 2, 4], vec![1, 2, 3]]);
        assert_eq!(d.undo_step(false), Some(Step::Row(0)), "Undo gets past it");
        // short because nothing comes off: the moment is the next one's
        let mut d = three();
        d.history_go(Step::Row(1), None, &by_number);
        assert!(!d.history_landed(&worn(&[1, 2, 3]), false, true, &by_number));
        assert_eq!((rows(&d), d.here()), (vec![vec![1], vec![1, 2, 3]], Some(1)));
    }

    #[test]
    fn a_late_piece_of_a_step_makes_no_moment() {
        let now = Instant::now();
        let mut d = three();
        let mut r = Recorder::default();
        r.back(&mut d, seen(&worn(&[1, 2, 3])), Step::Row(1), now);
        r.settle(&mut d, seen(&worn(&[1])), now);
        r.settle(&mut d, seen(&worn(&[1, 2])), now + GATHER * 4);
        assert_eq!(d.history.len(), 3);
    }

    #[test]
    fn an_object_that_arrived_is_waited_for_until_it_is_linked() {
        let now = Instant::now();
        let mut d = three();
        let mut r = Recorder::default();
        // back to a moment with piece 5, which is not worn
        d.history[1].items = worn(&[1, 5]);
        r.back(&mut d, seen(&worn(&[1, 2, 3])), Step::Row(1), now);
        let on_avatar: HashMap<Uuid, u8> = [(id(5), 2)].into_iter().collect();
        let linked = |list: &[u128]| -> HashSet<Uuid> { list.iter().map(|n| id(*n)).collect() };
        assert!(
            !r.unlinked(&linked(&[1]), &HashMap::new(), now),
            "not there yet: the wear is followed"
        );
        assert!(r.unlinked(&linked(&[1]), &on_avatar, now));
        assert!(!r.unlinked(&linked(&[1, 5]), &on_avatar, now));
        assert!(!r.unlinked(&linked(&[1]), &on_avatar, now + LINKED), "not for ever");
        r.settle(&mut d, seen(&worn(&[1, 5])), now);
        assert!(!r.unlinked(&linked(&[1]), &on_avatar, now), "nothing on its way");
    }

    #[test]
    fn only_pieces_that_take_nothing_off_go_on_beside() {
        let info = |id: Uuid| {
            let (asset_type, flags_type) = match id.as_u128() {
                1 => (super::super::AT_BODYPART, wt::SHAPE),
                2..=9 => (AT_OBJECT, 5),
                10 | 11 => (AT_CLOTHING, wt::PHYSICS),
                12 => (AT_CLOTHING, wt::SHIRT),
                _ => return None,
            };
            Some(ItemInfo {
                id,
                name: String::new(),
                asset_type,
                flags_type,
                copy: true,
                folders: Vec::new(),
            })
        };
        let pieces: Vec<Uuid> = [1, 2, 3, 3, 10, 11, 12, 99].into_iter().map(id).collect();
        assert_eq!(beside(&pieces, &worn(&[2]), info), vec![id(3), id(10), id(12)]);
        assert_eq!(beside(&pieces, &worn(&[2, 11]), info), vec![id(3), id(12)]);
    }
}
