// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer sources (indra/):
//   [Second Life viewer] llappearance/llwearabledata.cpp,
//   llappearance/llwearabletype.cpp, newview/llviewerjointattachment.cpp
//     Copyright (C) 2002-2012, Linden Research, Inc.
//     originally LGPL 2.1 only
// Translated to Rust and modified by the Aurora Viewer contributors from
// October 2026 on (dates in the Git history). LGPL 2.1 code is distributed
// here under GPL-3.0-or-later.
// See NOTICE.md.

//! Outfit Studio: the worn outfit laid out on places (hair, top, shoes,
//! the body as the base…), items and saved looks dropped on them and worn
//! at once, custom item categories with rule-based suggestions, pictures
//! for every item, and the history of worn states to go back to. Aurora's
//! own feature: none of the reference viewers has it. The wear limits are
//! the Second Life viewer's (LLWearableData::canAddWearable,
//! indra/llappearance/llwearabledata.cpp), the same ones `appearance::plan`
//! applies.
//!
//! What the Studio learns (an item's place, its categories, favourites,
//! the history) is kept in a file of the account's own folder
//! (`store.rs`). Nothing is written to the inventory's names or
//! descriptions, so other viewers still see plain items and outfits
//! (AGENTS.md, "No data of our own in shared places"). Every entry is keyed
//! by the original item's inventory id, never a link's, and no asset id is
//! kept.

pub mod addons;
pub mod along;
pub mod base;
pub mod bases;
pub mod beside;
pub mod board;
pub mod cache;
pub mod categories;
pub mod clash;
pub mod copies;
pub mod demo;
pub mod diff;
pub mod drawn_alphas;
pub mod extra_icons;
pub mod fit;
pub mod follow;
pub mod furniture;
pub mod furniture_words;
pub mod hidden;
pub mod history;
pub mod inbox;
pub mod inventory;
pub mod kit;
pub mod looks;
pub mod mirror;
pub mod my_versions;
pub mod photo_batch;
pub mod pictures;
pub mod pieces;
pub mod place_words;
pub mod product;
pub mod reading;
pub mod recall;
pub mod roles;
pub mod rule_update;
pub mod search;
pub mod sets;
pub mod settle;
pub mod shared;
pub mod shelf;
pub mod shuffle;
pub mod spotlight;
pub mod store;
pub mod tagging;
pub mod titles;
pub mod under;
pub mod unpack;
pub mod variants;
pub mod versions;
pub mod worn_look;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use uuid::Uuid;

pub const FILE: &str = "outfit_studio.json";
pub const FORMAT: &str = "aurora-outfit-studio";
pub const VERSION: u32 = 1;
/// Moments the history keeps, the oldest dropped first (`history`).
pub const HISTORY_LEN: usize = 40;
pub const MAX_RULES: usize = 200;
pub const MAX_CATEGORIES: usize = 100;
pub const MAX_NAME_CHARS: usize = 63;
/// Seconds an item may stay missing from a fully loaded inventory before
/// its entry is dropped.
pub const FORGET_AFTER_SECS: i64 = 30 * 24 * 3600;

pub const AT_CLOTHING: i32 = 5;
pub const AT_OBJECT: i32 = 6;
pub const AT_BODYPART: i32 = 13;

/// Wearable types (LLWearableType::EType, indra/llappearance/llwearabletype.h).
/// The whole table is kept, so that it reads against the source, even where
/// only the tests and the default rules use a type.
#[allow(dead_code)]
pub mod wt {
    pub const SHAPE: u8 = 0;
    pub const SKIN: u8 = 1;
    pub const HAIR: u8 = 2;
    pub const EYES: u8 = 3;
    pub const SHIRT: u8 = 4;
    pub const PANTS: u8 = 5;
    pub const SHOES: u8 = 6;
    pub const SOCKS: u8 = 7;
    pub const JACKET: u8 = 8;
    pub const GLOVES: u8 = 9;
    pub const UNDERSHIRT: u8 = 10;
    pub const UNDERPANTS: u8 = 11;
    pub const SKIRT: u8 = 12;
    pub const ALPHA: u8 = 13;
    pub const TATTOO: u8 = 14;
    pub const PHYSICS: u8 = 15;
    pub const UNIVERSAL: u8 = 16;
}

/// The HUD attachment points, 31 to 38 (LLViewerJointAttachment::getIsHUDAttachment
/// reads the group of avatar_lad.xml; the ids are fixed).
pub fn is_hud_point(point: u8) -> bool {
    (31..=38).contains(&point)
}

pub type CategoryId = String;

/// The categories every wardrobe has, in the order of the list. Their ids
/// stay as they were first written whatever the window calls them: "dresses"
/// shows as Combos.
pub const BUILTIN_CATEGORIES: &[&str] = &[
    "tops",
    "bottoms",
    "dresses",
    "underwear",
    "stockings",
    "shoes",
    "hair",
    "hats",
    "jewelry",
    "gloves",
    "ears",
    "held",
    "weapons",
    "huds",
    "body",
    "head",
    "skin",
    "makeup",
    "tattoos",
    "aos",
    "alphas",
    "other",
];

/// The state of the built-in rules a file was last brought up to
/// (`tagging::update_rules`): a rule that comes with a new build is added
/// once, and stays away when the user deletes it. 2, since builds that
/// wrote 1 knew no new rules yet.
pub const RULES_VERSION: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Category {
    pub id: CategoryId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Shown as a place of its own on the Studio's look
    /// (`board::own_place`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub place: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemMeta {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub categories: BTreeSet<CategoryId>,
    /// Suggestions the user turned down: a rule never proposes them again.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub declined: BTreeSet<CategoryId>,
    /// The place of the board the user put it on (`board::place_of`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<board::Place>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_worn: Option<i64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wear_count: u32,
    /// When a fully loaded inventory first lacked the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing_since: Option<i64>,
    /// "This is wearable": an object the wardrobe keeps whatever the
    /// furniture guess says (`furniture`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wearable: bool,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl ItemMeta {
    pub fn is_empty(&self) -> bool {
        self.categories.is_empty()
            && self.declined.is_empty()
            && self.place.is_none()
            && !self.favorite
            && self.last_worn.is_none()
            && self.wear_count == 0
            && !self.wearable
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    pub category: CategoryId,
    pub when: tagging::Condition,
}

fn yes() -> bool {
    true
}

/// An item to wear, on its point (0 for its own), added beside what holds
/// that point.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DraftItem {
    pub item: Uuid,
    pub point: u8,
}

/// One worn item of a history state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WornItem {
    pub item: Uuid,
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub point: u8,
    /// The clothing layer's place in its wearable type, 0 closest to the body.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub layer: u8,
}

fn is_zero_u8(n: &u8) -> bool {
    *n == 0
}

/// A moment of the history: what was worn since `at`, and the change that
/// led to it (`label`, empty when nothing named it: the first moment, a
/// change made outside the Studio).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at: i64,
    #[serde(default)]
    pub label: String,
    pub items: Vec<WornItem>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sort {
    #[default]
    Name,
    Kind,
    Point,
    FavoritesFirst,
    LastWorn,
    MostWorn,
}

/// How big the wardrobe's cards are drawn: its size menu, or Ctrl and the
/// mouse wheel over the cards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl CardSize {
    pub const ALL: [CardSize; 3] = [CardSize::Small, CardSize::Medium, CardSize::Large];

    pub fn is_default(&self) -> bool {
        *self == CardSize::default()
    }

    /// One size bigger (`grow`) or smaller, held at both ends.
    pub fn step(self, grow: bool) -> CardSize {
        let at = Self::ALL.iter().position(|s| *s == self).unwrap_or(1);
        let to = if grow {
            (at + 1).min(Self::ALL.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        Self::ALL[to]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    #[serde(default)]
    pub sort: Sort,
    /// The newest pieces first, whatever `sort` says: kept apart from it, so
    /// that an older build, which would not know the word, reads the file as
    /// before. Left out of the file while off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub newest_first: bool,
    /// Left out of the file at its default, so older builds read it as before.
    #[serde(default, skip_serializing_if = "CardSize::is_default")]
    pub card_size: CardSize,
    /// Every drop and click adds the piece beside what its place holds,
    /// never swapping it, until turned off; Shift then swaps once (the
    /// window's `clash::adds`). Left out of the file while off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub always_add: bool,
    /// "Skip furniture by itself" turned off: the wardrobe shows the
    /// objects that look like furniture too (`furniture`). Off by default,
    /// so the skip is on and left out of the file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_furniture: bool,
    /// Each version of an item on a card of its own: "Group versions into
    /// one card" turned off (`variants`). Left out of the file while off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub separate_variants: bool,
    /// A card of versions asks which to wear: "Wear the version for my body
    /// by itself" turned off (`variants::auto_pick`). Left out of the file
    /// while off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ask_variant: bool,
    /// The places locked to add (the lock in a place's header): a piece put
    /// on one goes on beside what it holds, as under Always add for that
    /// place alone, and Shift swaps once (`board::adds_on`). Left out of the
    /// file while none is.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub add_places: BTreeSet<board::Place>,
    /// "Show unpackers" turned on: the wardrobe shows the boxes and
    /// unpackers whose product is unpacked too (`unpack`); those still to
    /// unpack it always shows. Off by default, and then left out of the file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_unpackers: bool,
    /// "Hide demos" turned on: the wardrobe leaves out the cards whose
    /// pieces are all the maker's demos (`pieces::demo`). Off by default,
    /// and then left out of the file.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hide_demos: bool,
}

/// The whole file. Unknown fields are dropped on read (`tolerant`), so a
/// newer file costs its new values only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Data {
    #[serde(default = "format")]
    pub format: String,
    #[serde(default = "version")]
    pub version: u32,
    #[serde(default)]
    pub categories: Vec<Category>,
    #[serde(default)]
    pub items: BTreeMap<Uuid, ItemMeta>,
    #[serde(default = "tagging::default_rules")]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub view: View,
    /// The Studio's first-run help was dismissed ("Got it"); left out of the
    /// file until then, so a file from before it shows the help once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub intro_seen: bool,
    /// Folders the user hid from the Studio (`hidden`): what they and their
    /// subfolders hold never shows in the wardrobe. Left out of the file
    /// while empty, so older builds read it as before.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub hidden_folders: BTreeSet<Uuid>,
    /// The cards of versions grouped by hand ("Group these"), each by its
    /// items, the oldest first (`variants`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variant_groups: Vec<Vec<Uuid>>,
    /// Items the user took out of a card of versions found from the names
    /// ("Ungroup"): each stays a card of its own.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub variant_split: BTreeSet<Uuid>,
    /// Product folders that choose for themselves whether a click on their
    /// card of versions wears the version for the body by itself (true) or
    /// asks (false), whatever the Studio's switch says.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variant_folders: BTreeMap<Uuid, bool>,
    /// The saved looks marked as base outfits, switched to from the Body
    /// place (`bases`); left out of the file while there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bases: Vec<bases::BaseLook>,
    /// The body version picked once per store, for the product cards whose
    /// versions the worn body did not settle (`variants::store_of` → the
    /// body value, `variants::body_value`): "ask once and remember for that
    /// store". Left out of the file while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub store_bodies: BTreeMap<String, String>,
    /// The `RULES_VERSION` the rules were last brought up to; 0 in a file
    /// from before it.
    #[serde(default)]
    pub rules_version: u32,
    /// The moment of `history` the user is at (`history`): what is worn now,
    /// or on its way. Left out of the file while there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_at: Option<usize>,
    /// The state Undo leads to after the history was cleared, kept apart
    /// from the list until the next change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_kept: Option<HistoryEntry>,
    /// The `history::HISTORY_VERSION` the history was last brought up to; 0
    /// in a file from before it.
    #[serde(default)]
    pub history_version: u32,
    /// The alphas and HUDs the user put on by hand, without the piece they
    /// go with, the oldest first (`along::apart`): they stay on when that
    /// piece is replaced. Left out of the file while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub by_hand: Vec<Uuid>,
    /// What the user changed of the icons items without a picture show for
    /// the words of their names (`extra_icons`); left out of the file while
    /// they are as built in.
    #[serde(default, skip_serializing_if = "extra_icons::ExtraIcons::is_default")]
    pub extra_icons: extra_icons::ExtraIcons,
    /// The cards the user hid from the wardrobe ("Hide this card",
    /// `hidden`), each by the items it stands for, the one it showed first.
    /// Left out of the file while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_cards: Vec<Vec<Uuid>>,
    /// The user's own versions of a product (`my_versions`), by the folder
    /// each lies in: the colour of its dot, and whether it shows as a card of
    /// its own. Left out of the file while empty.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub my_versions: BTreeMap<Uuid, my_versions::Mark>,
    /// The alphas the user drew for a card (`drawn_alphas`), the oldest
    /// first. Left out of the file while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drawn_alphas: Vec<drawn_alphas::DrawnAlpha>,
}

fn format() -> String {
    FORMAT.into()
}

fn version() -> u32 {
    VERSION
}

impl Default for Data {
    fn default() -> Self {
        Self {
            format: format(),
            version: VERSION,
            categories: Vec::new(),
            items: BTreeMap::new(),
            rules: tagging::default_rules(),
            history: Vec::new(),
            view: View::default(),
            intro_seen: false,
            hidden_folders: BTreeSet::new(),
            variant_groups: Vec::new(),
            variant_split: BTreeSet::new(),
            variant_folders: BTreeMap::new(),
            bases: Vec::new(),
            store_bodies: BTreeMap::new(),
            rules_version: RULES_VERSION,
            history_at: None,
            history_kept: None,
            history_version: history::HISTORY_VERSION,
            by_hand: Vec::new(),
            extra_icons: extra_icons::ExtraIcons::default(),
            hidden_cards: Vec::new(),
            my_versions: BTreeMap::new(),
            drawn_alphas: Vec::new(),
        }
    }
}

impl Data {
    /// Brings a file read from disk within the limits, whatever wrote it:
    /// nil ids out, names cut, lists bounded, unknown categories left out of
    /// the items that named them.
    pub fn sanitize(&mut self) {
        self.format = FORMAT.into();
        self.version = VERSION;
        self.items.remove(&Uuid::nil());
        self.categories.retain(|c| !c.id.is_empty());
        dedup_by_id(&mut self.categories, |c| c.id.clone());
        self.categories.truncate(MAX_CATEGORIES);
        for category in &mut self.categories {
            if let Some(name) = &mut category.name {
                *name = clip_name(name);
            }
        }
        self.merge_twins();
        let known: BTreeSet<CategoryId> = self.category_ids().into_iter().collect();
        for meta in self.items.values_mut() {
            meta.categories.retain(|c| known.contains(c));
            meta.declined.retain(|c| known.contains(c));
        }
        self.items.retain(|_, meta| !meta.is_empty());
        // files from before the head rule left the skull out still ask for
        // it, and miss every head worn on another point
        for rule in &mut self.rules {
            if rule.id == tagging::HEAD_WORDS && rule.when.points == [2] && !rule.when.name_words.is_empty() {
                rule.when.points.clear();
            }
        }
        // the ring fingers went from a rule to a last guess of the board's
        // (`board::place_of`): an untouched rule of theirs from an older file
        // would still put a rigged piece worn there among the jewellery
        self.rules.retain(|r| {
            !(r.id == "ring-points" && r.when.points == [41, 42] && r.when.name_words.is_empty() && r.when.wearable_types.is_empty())
        });
        if self.rules_version < RULES_VERSION {
            tagging::update_rules(self);
            self.merge_twins();
        }
        // a newer build's number too: its rules for categories unknown here
        // go below, and it has to bring them again
        self.rules_version = RULES_VERSION;
        self.rules.retain(|r| known.contains(&r.category) && !r.id.is_empty());
        dedup_by_id(&mut self.rules, |r| r.id.clone());
        self.rules.truncate(MAX_RULES);
        self.sanitize_history();
        hidden::sanitize(&mut self.hidden_folders);
        hidden::sanitize_cards(&mut self.hidden_cards);
        variants::sanitize(self);
        self.sanitize_drawn_alphas();
        self.sanitize_bases();
        self.sanitize_by_hand();
        self.extra_icons.sanitize();
        my_versions::sanitize(&mut self.my_versions);
    }

    /// The built-in categories, without those the user made themselves
    /// before the Studio had them (`own_twin`).
    pub fn builtin_categories(&self) -> Vec<&'static str> {
        BUILTIN_CATEGORIES
            .iter()
            .copied()
            .filter(|id| self.own_twin(id).is_none())
            .collect()
    }

    /// The category of the user's that has the name of the built-in one
    /// `id` ("Makeup", "make-up"): theirs counts, and the rules of the
    /// built-in one belong to it.
    pub fn own_twin(&self, id: &str) -> Option<&CategoryId> {
        if !BUILTIN_CATEGORIES.contains(&id) {
            return None;
        }
        let same = |name: &str| same_category(&category_letters(name), id);
        self.categories.iter().find(|c| c.name.as_deref().is_some_and(same)).map(|c| &c.id)
    }

    /// The built-in category `id` stands for: itself, or for one of the
    /// user's the one whose name it has (`own_twin`). It gives its items the
    /// place of that one.
    pub fn builtin_of(&self, id: &str) -> Option<&'static str> {
        if let Some(built_in) = BUILTIN_CATEGORIES.iter().find(|b| **b == id) {
            return Some(built_in);
        }
        let letters = category_letters(self.categories.iter().find(|c| c.id == id)?.name.as_deref()?);
        let mut named = BUILTIN_CATEGORIES.iter().copied().filter(|b| same_category(&letters, b));
        // of two with one name the first is the twin
        named.find(|b| self.own_twin(b).is_some_and(|own| own == id))
    }

    /// Hands what a built-in category holds to the user's one of the same
    /// name (`own_twin`): its rules, and the items put in it by hand.
    pub(crate) fn merge_twins(&mut self) {
        for id in BUILTIN_CATEGORIES {
            let Some(own) = self.own_twin(id).cloned() else {
                continue;
            };
            for rule in self.rules.iter_mut().filter(|r| r.category == *id) {
                rule.category = own.clone();
            }
            for meta in self.items.values_mut() {
                for set in [&mut meta.categories, &mut meta.declined] {
                    if set.remove(*id) {
                        set.insert(own.clone());
                    }
                }
            }
        }
    }

    pub fn category_ids(&self) -> Vec<CategoryId> {
        self.builtin_categories()
            .into_iter()
            .map(str::to_string)
            .chain(self.categories.iter().map(|c| c.id.clone()))
            .collect()
    }

    pub fn add_category(&mut self, name: &str, color: Option<String>) -> Option<CategoryId> {
        let name = clip_name(name.trim());
        if name.is_empty() || self.categories.len() >= MAX_CATEGORIES {
            return None;
        }
        let id = format!("c{}", Uuid::new_v4().simple());
        self.categories.push(Category {
            id: id.clone(),
            name: Some(name),
            color,
            place: false,
        });
        self.merge_twins();
        Some(id)
    }

    /// Shows a category of the user's as a place of its own on the look.
    pub fn set_category_place(&mut self, id: &str, on: bool) {
        if let Some(c) = self.categories.iter_mut().find(|c| c.id == id) {
            c.place = on;
        }
    }

    pub fn remove_category(&mut self, id: &str) {
        if BUILTIN_CATEGORIES.contains(&id) {
            return;
        }
        let back = self.builtin_of(id);
        self.categories.retain(|c| c.id != id);
        // a built-in rule it had taken over goes back to its own category
        let start = tagging::default_rules();
        for rule in self.rules.iter_mut().filter(|r| r.category == id) {
            if let Some(own) = start.iter().find(|s| s.id == rule.id) {
                rule.category = own.category.clone();
            }
        }
        self.rules.retain(|r| r.category != id);
        // and what it had taken over by hand, put in or turned down
        for meta in self.items.values_mut() {
            for set in [&mut meta.categories, &mut meta.declined] {
                if set.remove(id)
                    && let Some(back) = back
                {
                    set.insert(back.into());
                }
            }
        }
        self.items.retain(|_, m| !m.is_empty());
        // another one of the user's may have that name too
        self.merge_twins();
    }

    fn meta_mut(&mut self, item: Uuid) -> Option<&mut ItemMeta> {
        (!item.is_nil()).then(|| self.items.entry(item).or_default())
    }

    fn prune(&mut self, item: Uuid) {
        if self.items.get(&item).is_some_and(ItemMeta::is_empty) {
            self.items.remove(&item);
        }
    }

    /// Puts an item in a category by hand, or takes it out; taking it out
    /// also declines the category, so no rule suggests it again.
    pub fn set_category(&mut self, item: Uuid, category: &str, on: bool) {
        if !self.category_ids().iter().any(|c| c == category) {
            return;
        }
        if let Some(meta) = self.meta_mut(item) {
            if on {
                meta.categories.insert(category.into());
                meta.declined.remove(category);
            } else {
                meta.categories.remove(category);
                meta.declined.insert(category.into());
            }
        }
        self.prune(item);
    }

    /// Puts an item on a place of the board, or back to the place its kind
    /// and the rules give it.
    pub fn set_place(&mut self, item: Uuid, place: Option<board::Place>) {
        if let Some(meta) = self.meta_mut(item) {
            meta.place = place.filter(|p| p.on_board());
        }
        self.prune(item);
    }

    pub fn set_favorite(&mut self, item: Uuid, favorite: bool) {
        if let Some(meta) = self.meta_mut(item) {
            meta.favorite = favorite;
        }
        self.prune(item);
    }

    /// Counts the items that came on since the last call, at `now`.
    pub fn note_worn(&mut self, came_on: impl IntoIterator<Item = Uuid>, now: i64) {
        for item in came_on {
            if let Some(meta) = self.meta_mut(item) {
                meta.last_worn = Some(now);
                meta.wear_count = meta.wear_count.saturating_add(1);
                meta.missing_since = None;
            }
        }
    }

    /// Forgets the entries of items a fully loaded inventory has lacked for
    /// `FORGET_AFTER_SECS`; `exists_item` answers for the original items.
    pub fn forget_missing(&mut self, exists_item: impl Fn(Uuid) -> bool, now: i64) {
        for (id, meta) in &mut self.items {
            if exists_item(*id) {
                meta.missing_since = None;
            } else if meta.missing_since.is_none() {
                meta.missing_since = Some(now);
            }
        }
        self.items
            .retain(|_, m| m.missing_since.is_none_or(|since| now.saturating_sub(since) < FORGET_AFTER_SECS));
    }
}

/// The letters and digits of a category's name, in lower case.
fn category_letters(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Whether a name with those letters (`category_letters`) is the built-in
/// category `id`'s, one or many ("Top", "tops").
fn same_category(letters: &str, id: &str) -> bool {
    letters.trim_end_matches('s') == id.trim_end_matches('s')
}

pub fn clip_name(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(MAX_NAME_CHARS).collect()
}

fn dedup_by_id<T, K: Ord>(list: &mut Vec<T>, key: impl Fn(&T) -> K) {
    let mut seen = BTreeSet::new();
    list.retain(|t| seen.insert(key(t)));
}

/// What the Studio knows of one inventory item, gathered from the
/// inventory by the caller: the original's kind, wearable type or saved
/// attachment point, name and copy right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: Uuid,
    pub name: String,
    pub asset_type: i32,
    /// The wearable type of clothing and body parts, the saved attachment
    /// point of objects (`flags & 0xff`, as `outfit_backup` reads them).
    pub flags_type: u8,
    pub copy: bool,
    /// The names of the folder it is in and of that folder's parent, the
    /// nearest first, user folders only: a product's folder often names
    /// what its pieces are when their own names do not.
    pub folders: Vec<String>,
}

impl ItemInfo {
    pub fn wearable_type(&self) -> Option<u8> {
        matches!(self.asset_type, AT_CLOTHING | AT_BODYPART).then_some(self.flags_type)
    }

    pub fn saved_point(&self) -> Option<u8> {
        (self.asset_type == AT_OBJECT).then_some(self.flags_type)
    }

    pub fn is_bodypart(&self) -> bool {
        self.asset_type == AT_BODYPART
    }

    pub fn is_clothing(&self) -> bool {
        self.asset_type == AT_CLOTHING
    }

    pub fn is_attachment(&self) -> bool {
        self.asset_type == AT_OBJECT
    }
}

#[cfg(test)]
mod tests;
