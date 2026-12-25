//! Puts on one card what `cluster` left apart by nothing but the words of a
//! version (`versions::read`): the tones of a skin, the strengths of a
//! tattoo, the numbers of a brow, a release. `cluster` compares names word
//! by word and is full of careful exceptions; this pass looks at what it
//! made and joins two pieces only when maker, kind and the rest of their
//! names are the same, so an unknown word still keeps two cards.
//!
//! In a product folder it runs behind `cluster` (`rejoin`); among loose
//! items (`loose`) it is the only thing that joins versions, and stricter:
//! two objects for two bodies stay two cards there.

use super::*;
use crate::world::outfit_studio::versions::{self, Cut, Found, Known, Sort};

/// A version, its name without the version's words, and whether the cells
/// `cluster` gave it stay beside the new ones.
struct Part {
    version: Version,
    cut: Cut,
    keep: bool,
    /// The cut that leaves the words in the name those cells show.
    whole: Option<Cut>,
}

/// A piece that may take others.
struct Joint {
    cluster: Cluster,
    parts: Vec<Part>,
    /// What only equal pieces share besides their names (`loose`).
    strict: String,
    /// Whether a word of its names says a version.
    tells: bool,
    /// The key it is joined by; `None` when its versions have several.
    key: Option<Same>,
    sort: Sort,
    joined: bool,
}

/// What the pieces of one card share: the class, the maker, whether they
/// are HUDs, the rest of the name.
type Same = (Class, Uuid, bool, String);

/// How the items of a class are read; the others take no part.
fn sort(class: Class) -> Option<Sort> {
    match class {
        Class::Object => Some(Sort::Object),
        Class::Paint | Class::Other(AT_BODYPART, wt::SKIN) => Some(Sort::Paint),
        Class::Other(AT_CLOTHING, wt::ALPHA) | Class::Other(AT_BODYPART, wt::HAIR) => Some(Sort::Layer),
        _ => None,
    }
}

/// Joins the pieces of a product folder whose names are the same without
/// the words of a version.
pub(super) fn rejoin(clusters: &mut Vec<Cluster>) {
    if clusters.len() < 2 || !clusters.iter().any(|c| sort(c.class).is_some()) {
        return;
    }
    let (joints, rest): (Vec<Cluster>, Vec<Cluster>) = std::mem::take(clusters).into_iter().partition(|c| sort(c.class).is_some());
    *clusters = rest;
    let joints = join(joints.into_iter().map(|c| (c, String::new(), false)).collect());
    clusters.extend(joints.into_iter().map(done));
}

/// The pieces (each with its `strict` words and whether a value of its
/// reading says a version) after both ways of joining.
fn join(list: Vec<(Cluster, String, bool)>) -> Vec<Joint> {
    let mut names: HashMap<(Class, Uuid), Vec<(&str, &[Term])>> = HashMap::new();
    for (c, ..) in &list {
        let own = c
            .versions
            .iter()
            .map(|v| (v.entry.said.name.as_str(), v.entry.said.terms.as_slice()));
        names.entry((c.class, c.creator)).or_default().extend(own);
    }
    let known: HashMap<(Class, Uuid), Known> = names.iter().map(|(key, own)| (*key, Known::of(own))).collect();
    let mut joints: Vec<Joint> = Vec::with_capacity(list.len());
    for (cluster, strict, told) in list {
        let (Some(sort), Some(known)) = (sort(cluster.class), known.get(&(cluster.class, cluster.creator))) else {
            continue;
        };
        joints.push(joint(cluster, (strict, told), sort, known));
    }
    let mut same: BTreeMap<Same, Vec<usize>> = BTreeMap::new();
    for (at, joint) in joints.iter().enumerate() {
        if let Some(key) = &joint.key {
            same.entry(key.clone()).or_default().push(at);
        }
    }
    let told = |list: &Vec<usize>| list.iter().any(|at| joints.get(*at).is_some_and(|j| j.tells));
    let same: Vec<Vec<usize>> = same.into_values().filter(told).collect();
    tones(merge(joints, same))
}

/// One piece read. All its versions must have one name without the words of
/// a version (then those replace the rows it has), or without them and the
/// words its rows show already.
fn joint(mut cluster: Cluster, (strict, told): (String, bool), sort: Sort, known: &Known) -> Joint {
    let cut = |v: &Version, rows: bool| {
        let said = &v.entry.said;
        let mut skip: Vec<usize> = v.half.as_ref().and_then(|h| h.term).into_iter().collect();
        if rows {
            skip.extend(&v.own);
        }
        let mut cut = versions::read(&said.name, &said.terms, &v.entry.reading.values, &skip, sort, known);
        // "Mira Skin - Honey - Brows": the brows are a choice of the skin,
        // and honey is its tone, not their colour
        if sort == Sort::Paint && said.terms.iter().any(|t| t.key() == "skin") {
            let colour = versions::Row::Value(product::Key::Colour);
            let tone = |at: &usize| said.terms.get(*at).is_some_and(|t| versions::tone(t.key()));
            for found in cut.found.extract_if(.., |f| f.row == colour && f.words.iter().all(tone)) {
                cut.rest.extend(found.words);
            }
            cut.rest.sort_unstable();
        }
        cut
    };
    let versions = std::mem::take(&mut cluster.versions);
    let mut cuts: Vec<Cut> = versions.iter().map(|v| cut(v, false)).collect();
    let name = |cuts: &[Cut]| -> Option<String> {
        let mut all = versions.iter().zip(cuts).map(|(v, cut)| joined_keys(&v.entry, &cut.rest));
        let first = all.next()?;
        all.all(|own| own == first).then_some(first)
    };
    let mut rest = name(&cuts);
    let mut wholes: Vec<Option<Cut>> = Vec::new();
    if rest.is_none() {
        let other: Vec<Cut> = versions.iter().map(|v| cut(v, true)).collect();
        rest = name(&other);
        if rest.is_some() {
            wholes = std::mem::replace(&mut cuts, other).into_iter().map(Some).collect();
        }
    }
    wholes.resize(versions.len(), None);
    let hud = versions.iter().all(|v| is_hud(&v.entry));
    let says = |rest: &String| rest.split(' ').any(|w| w.chars().filter(|c| c.is_alphabetic()).nth(1).is_some());
    Joint {
        key: rest
            .filter(says)
            .map(|rest| (cluster.class, cluster.creator, hud, format!("{rest}\u{1}{strict}"))),
        tells: told || cuts.iter().any(|cut| !cut.found.is_empty() || cut.release.is_some()),
        parts: versions
            .into_iter()
            .zip(cuts.into_iter().zip(wholes))
            .map(|(version, (cut, whole))| Part {
                version,
                cut,
                keep: whole.is_some(),
                whole,
            })
            .collect(),
        cluster,
        strict,
        sort,
        joined: false,
    }
}

/// Puts the pieces of each list on one, but for more versions than a card
/// takes.
fn merge(joints: Vec<Joint>, lists: Vec<Vec<usize>>) -> Vec<Joint> {
    let mut left: Vec<Option<Joint>> = joints.into_iter().map(Some).collect();
    for list in lists {
        let count: usize = list.iter().filter_map(|at| left.get(*at)?.as_ref()).map(|j| j.parts.len()).sum();
        if list.len() < 2 || count > MAX_FOUND {
            continue;
        }
        let mut all = list.iter().filter_map(|at| left.get_mut(*at).and_then(Option::take));
        let Some(mut first) = all.next() else {
            continue;
        };
        for other in all {
            first.parts.extend(other.parts);
            first.tells |= other.tells;
            let (own, more) = (&mut first.cluster, other.cluster);
            own.name.retain(|w| more.name.contains(w));
            own.words.extend(more.words);
            own.hair |= more.hair;
            own.whole &= more.whole;
        }
        first.joined = true;
        if let Some(slot) = list.first().and_then(|at| left.get_mut(*at)) {
            *slot = Some(first);
        }
    }
    left.into_iter().flatten().collect()
}

/// Words of what has the tones of a skin, also in the name of a tattoo. A
/// "Face Tattoo" or a "Body Tattoo" is one of motifs.
const ON_SKIN: &[&str] = &["skin", "ear", "scalp", "eyelid"];

/// Joins the pieces that differ by a tone standing as a part of its own
/// ("Mira Skin - Snow", "Mira Skin - Frost"). A tone no list knows ("Grey
/// Imp") is one among tones that are known.
fn tones(mut joints: Vec<Joint>) -> Vec<Joint> {
    // by the place of the part and the name without it
    type Place = (Class, Uuid, bool, usize, String);
    // one alone may have its tones in a row already
    for part in joints.iter_mut().filter(|j| !j.joined).flat_map(|j| &mut j.parts) {
        if let Some(whole) = part.whole.take() {
            (part.cut, part.keep) = (whole, false);
        }
    }
    let mut found: BTreeMap<Place, Vec<(usize, Vec<Vec<usize>>)>> = BTreeMap::new();
    for (at, joint) in joints.iter().enumerate().filter(|(_, j)| j.sort == Sort::Paint) {
        for ((place, rest), words) in toned(joint) {
            let hud = joint.parts.iter().all(|p| is_hud(&p.version.entry));
            let rest = format!("{rest}\u{1}{}", joint.strict);
            found
                .entry((joint.cluster.class, joint.cluster.creator, hud, place, rest))
                .or_default()
                .push((at, words));
        }
    }
    let mut lists: Vec<Vec<(usize, Vec<Vec<usize>>)>> = found.into_values().filter(|list| list.len() > 1).collect();
    lists.retain(|list| {
        // a rose and a ghost are motifs of a tattoo, no tones
        let says = |words: &[&str]| {
            let mut parts = list.iter().filter_map(|(at, _)| joints.get(*at)).flat_map(|j| &j.parts);
            parts.any(|p| p.version.entry.said.terms.iter().any(|t| words.contains(&t.key())))
        };
        if says(&["tattoo", "tat", "ink"]) && !says(ON_SKIN) {
            return false;
        }
        // every value, and whether it is a known tone
        let mut values: HashMap<String, bool> = HashMap::new();
        for (at, words) in list {
            for (part, own) in joints.get(*at).into_iter().flat_map(|j| &j.parts).zip(words) {
                let keys = joined_keys(&part.version.entry, own);
                let known = keys.split(' ').all(versions::tone);
                values.insert(keys, known);
            }
        }
        let known = values.values().filter(|known| **known).count();
        known > 1 && known * 2 >= values.len()
    });
    lists.sort_by_key(|list| std::cmp::Reverse(list.len()));
    let mut used: HashSet<usize> = HashSet::new();
    let mut same: Vec<Vec<usize>> = Vec::new();
    for list in lists {
        if list.iter().any(|(at, _)| used.contains(at)) {
            continue;
        }
        let row = versions::Row::Value(product::Key::Named(product::TONE));
        for (at, words) in &list {
            used.insert(*at);
            let Some(joint) = joints.get_mut(*at) else {
                continue;
            };
            for (part, own) in joint.parts.iter_mut().zip(words) {
                part.cut.rest.retain(|i| !own.contains(i));
                part.cut.found.push(Found {
                    row: row.clone(),
                    label: product::TONE.to_string(),
                    text: written(&part.version.entry, own),
                    words: own.clone(),
                });
            }
        }
        same.push(list.into_iter().map(|(at, _)| at).collect());
    }
    merge(joints, same)
}

/// Where the versions of a piece may name a tone: the place of a part of one
/// or two words, the name without it (the same for all of them), and the
/// part's words in each.
fn toned(joint: &Joint) -> Vec<((usize, String), Vec<Vec<usize>>)> {
    let tone = |f: &Found| f.row == versions::Row::Value(product::Key::Named(product::TONE));
    let mut out: Vec<((usize, String), Vec<Vec<usize>>)> = Vec::new();
    for (n, part) in joint.parts.iter().enumerate() {
        let terms = &part.version.entry.said.terms;
        if part.cut.found.iter().any(tone) || versions::clothing(terms) {
            return Vec::new();
        }
        let mut sections: Vec<Vec<usize>> = Vec::new();
        let mut last = 0;
        for at in &part.cut.rest {
            let parted = terms.get(last + 1..=*at).is_some_and(|between| between.iter().any(|t| t.hard));
            match sections.last_mut().filter(|_| !parted) {
                Some(own) => own.push(*at),
                None => sections.push(vec![*at]),
            }
            last = *at;
        }
        if sections.len() < 2 {
            return Vec::new();
        }
        let mut own: Vec<((usize, String), Vec<usize>)> = Vec::new();
        for (place, words) in sections.iter().enumerate().filter(|(_, words)| words.len() < 3) {
            let rest: Vec<usize> = part.cut.rest.iter().copied().filter(|i| !words.contains(i)).collect();
            own.push(((place, joined_keys(&part.version.entry, &rest)), words.clone()));
        }
        if n == 0 {
            out = own.into_iter().map(|(key, words)| (key, vec![words])).collect();
            continue;
        }
        out.retain_mut(|(key, words)| {
            let same = own.iter().find(|(own, _)| own == key);
            words.extend(same.map(|(_, w)| w.clone()));
            same.is_some()
        });
    }
    out
}

/// The piece with the rows its versions' words make; one that was not joined
/// as `cluster` made it.
fn done(joint: Joint) -> Cluster {
    let Joint {
        mut cluster,
        parts,
        joined,
        ..
    } = joint;
    if !joined {
        cluster.versions = parts.into_iter().map(|p| p.version).collect();
        return cluster;
    }
    // what all versions say belongs to the name
    let value = |cut: &Cut, row: &versions::Row| cut.found.iter().find(|f| f.row == *row).map(|f| f.text.to_lowercase());
    let shared: Vec<versions::Row> = parts.first().map_or_else(Vec::new, |first| {
        let rows = first.cut.found.iter().map(|f| &f.row);
        let same = |row: &&versions::Row| {
            parts
                .iter()
                .all(|p| value(&p.cut, row) == value(&first.cut, row) && p.cut.over.is_empty())
        };
        rows.filter(same).cloned().collect()
    });
    let mut releases: Vec<Option<String>> = Vec::with_capacity(parts.len());
    let mut rest: HashSet<String> = HashSet::new();
    for part in parts {
        let Part {
            mut version, cut, keep, ..
        } = part;
        if !keep {
            version.cells.clear();
            version.shown = version
                .half
                .iter()
                .filter(|h| h.term.is_some())
                .map(|h| h.text.to_lowercase())
                .collect();
        }
        for found in cut.found.iter().filter(|f| !shared.contains(&f.row)) {
            let slot = match &found.row {
                versions::Row::Value(key) => Slot::Value(key.clone()),
                versions::Row::Style => Slot::Style,
                versions::Row::Word(family) => Slot::Word(family),
            };
            let pos = LATER + found.words.first().copied().unwrap_or(0);
            let mut cell = Cell::plain(slot, found.text.clone(), pos);
            cell.label.clone_from(&found.label);
            match version.cells.iter_mut().find(|c| c.slot == cell.slot) {
                Some(known) => known.add(&cell.key, &cell.text),
                None => version.cells.push(cell),
            }
            version.show(&found.words);
        }
        version.show(&cut.gone);
        rest.extend(
            cut.rest
                .iter()
                .filter_map(|at| version.entry.said.terms.get(*at))
                .map(|t| t.key().to_string()),
        );
        version.over = cut.over;
        releases.push(cut.release);
        cluster.versions.push(version);
    }
    tell_releases(&mut cluster.versions, releases);
    let shows = |word: &String| cluster.versions.iter().any(|v| v.shown.iter().any(|w| pieces::key(w) == word));
    cluster.name.retain(|w| rest.contains(w) || !shows(w));
    cluster.pieces.clear();
    for piece in cluster.name.iter().filter_map(|w| Word::read(w).piece) {
        if !cluster.pieces.contains(&piece) {
            cluster.pieces.push(piece);
        }
    }
    cluster
}

impl Version {
    /// Words of its name its rows say or that say nothing: no part of the
    /// title, whose words are letters and digits alone ("v312b").
    fn show(&mut self, words: &[usize]) {
        for t in words.iter().filter_map(|at| self.entry.said.terms.get(*at)) {
            let lower = t.text.to_lowercase();
            let bare: String = lower.chars().filter(|c| c.is_alphanumeric()).collect();
            if bare != lower {
                self.shown.push(bare);
            }
            self.shown.push(lower);
        }
    }
}

/// Gives the versions the release their names say, where nothing else tells
/// two of them apart.
fn tell_releases(versions: &mut [Version], releases: Vec<Option<String>>) {
    let mut told: HashMap<String, String> = HashMap::new();
    let alike = versions.iter().any(|v| {
        let mut key: String = value_cells(v, &BTreeSet::new())
            .iter()
            .map(|c| format!("{:?}{}\u{1}", c.slot, c.key))
            .collect();
        key.push_str(&format!("{:?}{:?}", v.entry.kind, v.half.as_ref().map(|h| h.first)));
        let name = &v.entry.said.name;
        told.insert(key, name.clone()).is_some_and(|other| other != *name)
    });
    if !alike {
        return;
    }
    for (v, release) in versions.iter_mut().zip(releases) {
        if let Some(release) = release {
            let mut cell = Cell::plain(Slot::Value(product::Key::Named(product::VERSION)), release, LATER);
            cell.label = product::VERSION.to_string();
            v.cells.push(cell);
        }
    }
}

/// The loose items of a folder that may be versions of one thing, by the
/// words of their names that are neither numbers nor a version's: only
/// these are read.
pub(super) fn alike(list: &[(&InvItem, super::Kind)]) -> HashSet<Uuid> {
    let mut same: HashMap<(Uuid, Class, String), Vec<&InvItem>> = HashMap::new();
    for (it, kind) in list {
        let class = class(*kind);
        if sort(class).is_some() {
            same.entry((it.creator, class, versions::rough(&it.name))).or_default().push(it);
        }
    }
    let several = |list: &Vec<&InvItem>| list.iter().any(|it| list.first().is_some_and(|first| first.name != it.name));
    let same = same.into_iter().filter(|((.., words), list)| !words.is_empty() && several(list));
    same.flat_map(|(_, list)| list).map(|it| it.id).collect()
}

/// What a loose item must share with another one besides its name: for an
/// object its bodies and every value but its release, for a layer what no
/// number, strength or release is, and whether a value of its name says
/// which version it is.
fn strict(e: &Entry, sort: Sort) -> (String, bool) {
    let clothing = versions::clothing(&e.said.terms);
    let counts = |v: &&product::Value| match (&v.key, sort) {
        (product::Key::Named(product::VERSION), _) => true,
        (_, Sort::Object) => false,
        (product::Key::Named(_), _) => !clothing,
        _ => v.form == Form::LabelFirst && !clothing,
    };
    // the words of a makeup's colour are among those of the name
    let values = e.reading.values.iter().filter(|v| v.key != product::Key::Colour);
    let (told, fixed): (Vec<_>, Vec<_>) = values.partition(counts);
    let mut words: Vec<String> = fixed.iter().map(|v| format!("{:?}{}", v.key, v.text.to_lowercase())).collect();
    words.extend(e.said.terms.iter().filter(|t| t.from == From::Extra).map(|t| t.key().to_string()));
    if sort == Sort::Object {
        words.extend(e.reading.bodies.iter().map(|b| b.text.to_lowercase()));
    }
    // "1.5" may be a length
    let number = |w: &&str| w.contains('.') && !versions::release(w);
    words.extend(e.said.name.split(' ').filter(number).map(str::to_string));
    (words.join("\u{1}"), !told.is_empty())
}

/// The cards of loose items that are versions of one thing: pushed onto
/// `out` with the HUDs and alphas that hang on any of them, which are taken
/// out of `hung`. A half of a pair takes no part, nor does a HUD or an alpha
/// that goes with a piece.
pub(super) fn loose(
    inv: &Inventory,
    used: &HashMap<Uuid, u32>,
    titles: &mut Titles,
    (folder, pieces, parts): (Uuid, &[Entry], &[Entry]),
    paired: &HashSet<usize>,
    pairs: &BTreeMap<usize, usize>,
    hung: &mut BTreeMap<usize, (Vec<&Entry>, Vec<&Entry>)>,
    out: &mut Vec<Group>,
) {
    let taken: HashSet<Uuid> = hung
        .values()
        .flat_map(|(huds, alphas)| huds.iter().chain(alphas))
        .map(|e| e.id)
        .collect();
    let single = pieces
        .iter()
        .enumerate()
        .filter(|(at, _)| !paired.contains(at) && !pairs.contains_key(at))
        .map(|(_, e)| e);
    let mut list: Vec<(Cluster, String, bool)> = Vec::new();
    for e in single.chain(parts.iter().filter(|e| !taken.contains(&e.id))) {
        let class = class(e.kind);
        let Some(sort) = sort(class) else {
            continue;
        };
        let keys = e.said.terms.iter().filter(|t| t.own() && !t.joins()).map(|t| t.key().to_string());
        let cluster = Cluster {
            name: keys.collect(),
            words: e.said.terms.iter().map(|t| t.key().to_string()).collect(),
            versions: vec![Version::plain(e.clone())],
            creator: e.creator,
            class,
            pieces: Vec::new(),
            hair: e.hair(),
            whole: e.said.whole,
            extra: false,
        };
        let (strict, told) = strict(e, sort);
        list.push((cluster, strict, told));
    }
    let at: HashMap<Uuid, usize> = pieces.iter().enumerate().map(|(at, e)| (e.id, at)).collect();
    for joint in join(list).into_iter().filter(|j| j.joined) {
        let names: HashSet<&str> = joint.parts.iter().map(|p| p.version.entry.said.name.as_str()).collect();
        if names.len() < 2 {
            // copies of one item, no versions
            continue;
        }
        let c = done(joint);
        let shown = Shown {
            words: c.versions.iter().flat_map(|v| &v.shown).cloned().collect(),
            name: c.name,
        };
        let mut with: (BTreeMap<Uuid, &Entry>, BTreeMap<Uuid, &Entry>) = Default::default();
        for v in &c.versions {
            if let Some((huds, alphas)) = at.get(&v.entry.id).and_then(|at| hung.remove(at)) {
                with.0.extend(huds.into_iter().map(|e| (e.id, e)));
                with.1.extend(alphas.into_iter().map(|e| (e.id, e)));
            }
        }
        let Some(card) = c.versions.first().map(|v| CardWords::loose(&v.entry)) else {
            continue;
        };
        let main = piece(inv, used, c.versions, true);
        let purposes = |list: &BTreeMap<Uuid, &Entry>| {
            let own = list.values().map(|e| card.purpose(&main.rows, &main.fits, &main.picks, (e, 1)));
            own.collect::<Vec<Purpose>>()
        };
        let first = main.members.first().copied();
        let mut group = Group {
            folder: Some(folder),
            title: first.and_then(|first| {
                let title = title_of(&titles.of(inv, first), &shown, false, None)?;
                // no piece beside it says what it is
                let called = pieces::units(name_of(inv, first))
                    .into_iter()
                    .find(|w| matches!(pieces::key(&w.to_lowercase()), "hud" | "alpha"));
                Some(called.map_or_else(|| title.clone(), |called| format!("{title} {called}")))
            }),
            hud_purposes: purposes(&with.0),
            huds: with.0.into_keys().collect(),
            alpha_purposes: purposes(&with.1),
            alphas: with.1.into_keys().collect(),
            covers: card.covers,
            members: main.members,
            rows: main.rows,
            picks: main.picks,
            together: main.together,
            copies: main.copies,
            fits: main.fits,
            ..Group::default()
        };
        group.used = used_of(&group, used);
        out.push(group);
    }
}
