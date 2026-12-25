//! The card of a kit of layers (`kit`): tights the wearer stacks from
//! painted layers, numbered in the order they are worn. The hose is the
//! card's piece, with a row for its cut and one for its colour; every other
//! layer goes on with it as an extra, off until turned on. An extra that
//! comes in the hose's colours takes the hose's (`follow`), the window shows
//! no row for it: a waistband in another colour than its hose is never
//! asked for (decided with the user).
//!
//! Clothing colours stay cards of their own elsewhere. Here they are a row
//! since the colours of a kit are many times its cuts, and nothing but the
//! whole stack is ever worn.

use super::*;
use crate::world::outfit_studio::kit::{self, Layer};

struct Part {
    id: Uuid,
    created: i64,
    layer: Layer,
}

/// Versions told apart by cut and colour.
#[derive(Default)]
struct Table {
    members: Vec<Uuid>,
    rows: Vec<Row>,
    picks: Vec<Vec<u16>>,
    copies: Vec<(Uuid, Vec<Uuid>)>,
}

/// The user's own copies of a product's pieces, each folder of them with its
/// name (`Unit::variations`).
type Copied = Vec<(Uuid, String, Vec<Entry>)>;

/// Takes the layers of a kit out of a product folder's `entries` and makes
/// their card, the user's own `variations` of them on it; `None`, and
/// nothing taken, for any other folder.
pub(super) fn take(
    inv: &Inventory,
    used: &HashMap<Uuid, u32>,
    folder: Uuid,
    (entries, variations): (&mut Vec<Entry>, &mut Copied),
) -> Option<Group> {
    let named = folder_name(inv, folder);
    if !kit::of_legs(named) {
        return None;
    }
    let painted = |e: &Entry| matches!(e.kind, Kind::Wearable(AT_CLOTHING, wt::TATTOO | wt::UNIVERSAL));
    let found = entries.iter().filter(|e| painted(e));
    let found: Vec<(Uuid, Part)> = found
        .filter_map(|e| {
            let part = Part {
                id: e.id,
                created: e.created,
                layer: kit::read(name_of(inv, e.id))?,
            };
            Some((e.creator, part))
        })
        .collect();
    let mut makers: BTreeMap<Uuid, usize> = BTreeMap::new();
    for (maker, _) in &found {
        *makers.entry(*maker).or_default() += 1;
    }
    let maker = makers.into_iter().max_by_key(|(_, count)| *count)?.0;
    let parts = found.into_iter().filter(|(own, _)| *own == maker).map(|(_, part)| part);
    let hose = |part: &Part| part.layer.coloured && !part.layer.beside;
    let parts: Vec<Part> = parts.collect();
    let mut numbers: BTreeMap<u8, BTreeSet<(String, String)>> = BTreeMap::new();
    for part in parts.iter().filter(|part| hose(part)) {
        let own = (part.layer.style.join(" ").to_lowercase(), part.layer.colour.to_lowercase());
        numbers.entry(part.layer.number).or_default().insert(own);
    }
    let (number, count) = numbers
        .into_iter()
        .map(|(number, own)| (number, own.len()))
        .max_by_key(|(number, count)| (*count, std::cmp::Reverse(*number)))?;
    let (main, others): (Vec<Part>, Vec<Part>) = parts.into_iter().partition(|part| part.layer.number == number && hose(part));
    // the numbers must be those of a stack: some other layer goes over or
    // under the hose
    if count < kit::LEAST || !others.iter().any(|part| part.layer.number != number) {
        return None;
    }
    let taken: HashSet<Uuid> = main.iter().chain(&others).map(|part| part.id).collect();
    // the cut the folder is named after first
    let title: HashSet<String> = lower_words(named).collect();
    let plain = |style: &str| lower_words(style).all(|w| title.contains(&w));
    let main = table(
        "Style",
        main.into_iter().map(|part| (part.layer.style.join(" "), part)).collect(),
        plain,
    );
    let mut copies = main.copies;
    // the others by what they are, the last word of it: "Waistband" and
    // "Scallop Waistband" are one switch, "Swirl Legs" and "Swirl Arms" two
    let mut by_noun: BTreeMap<(u8, String), Vec<Part>> = BTreeMap::new();
    for part in others {
        let noun = part.layer.style.last().map(|w| w.to_lowercase()).unwrap_or_default();
        by_noun.entry((part.layer.number, noun)).or_default().push(part);
    }
    let mut extras: Vec<Extra> = Vec::new();
    for list in by_noun.into_values() {
        let whole = list.first().map(|part| part.layer.style.join(" ")).unwrap_or_default();
        let one = list.iter().all(|part| part.layer.style.join(" ").eq_ignore_ascii_case(&whole));
        let noun = list.first().and_then(|part| part.layer.style.last()).cloned().unwrap_or_default();
        let cut = |part: &Part| {
            part.layer
                .style
                .split_last()
                .map(|(_, before)| before.join(" "))
                .unwrap_or_default()
        };
        let list = list
            .into_iter()
            .map(|part| (if one { String::new() } else { cut(&part) }, part))
            .collect();
        let own = table("", list, str::is_empty);
        copies.extend(own.copies);
        extras.push(Extra {
            label: if one { whole } else { noun },
            members: own.members,
            rows: own.rows,
            picks: own.picks,
            ..Extra::default()
        });
    }
    let shown: HashSet<Uuid> = main.members.iter().chain(extras.iter().flat_map(|e| &e.members)).copied().collect();
    let variations = own_versions(inv, &shown, entries, variations);
    entries.retain(|e| !taken.contains(&e.id));
    let mut group = Group {
        fits: vec![Vec::new(); main.members.len()],
        members: main.members,
        folder: Some(folder),
        title: Some(kit::title(named)),
        rows: main.rows,
        picks: main.picks,
        extras,
        copies,
        variations,
        ..Group::default()
    };
    group.used = used_of(&group, used);
    Some(group)
}

/// The user's own versions of the kit's layers on the card (`shown`), by
/// name: taken out of the folder's `variations`, what else lies in them stays
/// there. A folder with the same layer in several cuts or colours is another
/// unpacking of the kit, nothing to wear at once.
fn own_versions(inv: &Inventory, shown: &HashSet<Uuid>, entries: &[Entry], variations: &mut Copied) -> Vec<Variation> {
    let layers: HashSet<Same> = entries.iter().filter(|e| shown.contains(&e.id)).map(same).collect();
    let mut out: Vec<Variation> = Vec::new();
    for (folder, label, list) in variations.iter_mut() {
        let mut names: BTreeMap<(u8, bool), BTreeSet<&str>> = BTreeMap::new();
        for e in list.iter().filter(|e| layers.contains(&same(e))) {
            let name = name_of(inv, e.id);
            if let Some(layer) = kit::read(name).filter(|layer| layer.coloured) {
                names.entry((layer.number, layer.beside)).or_default().insert(name);
            }
        }
        if names.values().any(|names| names.len() > 1) {
            continue;
        }
        let (own, rest): (Vec<Entry>, Vec<Entry>) = std::mem::take(list).into_iter().partition(|e| layers.contains(&same(e)));
        *list = rest;
        if own.is_empty() {
            continue;
        }
        let mut items: Vec<Uuid> = own.iter().map(|e| e.id).collect();
        items.sort_by_cached_key(|id| (natural_order::key(name_of(inv, *id)), *id));
        out.push(Variation {
            folder: *folder,
            label: label.clone(),
            items,
        });
    }
    variations.retain(|(_, _, list)| !list.is_empty());
    out.sort_by_cached_key(|own| (natural_order::key(&own.label), own.folder));
    out
}

fn lower_words(text: &str) -> impl Iterator<Item = String> + '_ {
    let words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    words.map(str::to_lowercase)
}

/// The rows of a list of layers, each with its cut: the cuts, those `first`
/// says at the front, then the colours by name. Of two layers of one cut
/// and colour the newest is the version, the others its copies. `label`: the
/// name of the row of cuts.
fn table(label: &str, list: Vec<(String, Part)>, first: impl Fn(&str) -> bool) -> Table {
    let mut cells: BTreeMap<(bool, natural_order::Key, String, String), Vec<(String, Part)>> = BTreeMap::new();
    for (cut, part) in list {
        let key = (
            !first(&cut),
            natural_order::key(&cut.to_lowercase()),
            cut.to_lowercase(),
            part.layer.colour.to_lowercase(),
        );
        cells.entry(key).or_default().push((cut, part));
    }
    let mut out = Table::default();
    let (mut cuts, mut colours): (Vec<String>, Vec<String>) = Default::default();
    let mut own: Vec<(String, String)> = Vec::new();
    for mut list in cells.into_values() {
        list.sort_by_key(|(_, part)| (std::cmp::Reverse(part.created), part.id));
        let mut list = list.into_iter();
        let Some((cut, part)) = list.next() else {
            continue;
        };
        let more: Vec<Uuid> = list.map(|(_, copy)| copy.id).collect();
        if !more.is_empty() {
            out.copies.push((part.id, more));
        }
        out.members.push(part.id);
        for (values, value) in [(&mut cuts, &cut), (&mut colours, &part.layer.colour)] {
            if !values.iter().any(|v| v.eq_ignore_ascii_case(value)) {
                values.push(value.clone());
            }
        }
        own.push((cut, part.layer.colour));
    }
    colours.sort_by_cached_key(|colour| natural_order::key(&colour.to_lowercase()));
    let at = |values: &[String], value: &str| values.iter().position(|v| v.eq_ignore_ascii_case(value)).map_or(0, |at| at as u16);
    out.picks = own
        .iter()
        .map(|(cut, colour)| {
            let mut picks = Vec::new();
            if cuts.len() > 1 {
                picks.push(at(&cuts, cut));
            }
            if colours.len() > 1 {
                picks.push(at(&colours, colour));
            }
            picks
        })
        .collect();
    if cuts.len() > 1 {
        out.rows.push(Row {
            label: label.to_string(),
            kind: RowKind::Choice,
            values: cuts,
        });
    }
    if colours.len() > 1 {
        out.rows.push(Row {
            label: String::new(),
            kind: RowKind::Colour,
            values: colours,
        });
    }
    if out.rows.is_empty() {
        out.picks.clear();
    }
    out
}
