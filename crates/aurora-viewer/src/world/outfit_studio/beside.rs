//! Which HUDs and alphas of a product card (`variants`) go on with the
//! version worn (Aurora's own: none of the reference viewers has it).
//!
//! What each is for is read from its name (`Purpose`): the bodies it names,
//! the values it names in the card's rows ("High", "Ripped"), how well its
//! words fit the card's piece and, of an alpha, the part of the body it
//! hides ("Feet", "Upper"). One for another body, for a shape of it the
//! version is not cut for, for the other sex or for another value of a row
//! than the version has never goes on by itself, nor does an alpha for
//! another maker's mesh head than the one worn: it is only offered.

use super::fit::{self, Brand};
use super::variants::{Body, Choice, Fit, Group, version};
use super::{drawn_alphas, pieces};
use uuid::Uuid;

/// What a HUD or an alpha of a card is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purpose {
    /// The bodies it names; empty for every one.
    pub fits: Vec<Fit>,
    /// The makers of the mesh heads an alpha names (`base::head_makers`);
    /// empty for any head, where the card's piece or a row says the head
    /// itself, and of a HUD.
    pub heads: Vec<&'static str>,
    /// The values it names in each of the card's rows (`Group::rows`).
    pub values: Vec<Vec<u16>>,
    /// How well its words fit the piece, the best the highest; 0 for one
    /// only offered ("Shorts" on the suit).
    pub rank: u8,
    /// The parts of the body it hides, of those the piece covers
    /// (`pieces::area`); 0 when it names none.
    pub areas: u8,
    /// How many words of its own it says that the card does not.
    pub strange: u8,
}

impl Default for Purpose {
    fn default() -> Self {
        Self {
            fits: Vec::new(),
            heads: Vec::new(),
            values: Vec::new(),
            rank: 1,
            areas: 0,
            strange: 0,
        }
    }
}

/// How well one fits a version, the better the higher: its words, the values
/// of the rows it names, the body, the head.
type Score = (u8, usize, u8, bool, std::cmp::Reverse<u8>);

impl Purpose {
    /// `None` for one that is not for `version` (its place in the card) on
    /// the worn body and head. While the worn head is not known, one for any
    /// head may go on.
    fn score(&self, group: &Group, member: Option<usize>, body: &Body) -> Option<Score> {
        let fits = member.and_then(|m| group.fits.get(m)).map(Vec::as_slice).unwrap_or_default();
        let suits = suits(&self.fits, fits, body);
        let head = body.heads.iter().any(|worn| self.heads.contains(worn));
        if !(head || body.heads.is_empty() || self.heads.is_empty()) {
            return None;
        }
        let picks = member.and_then(|m| group.picks.get(m)).map(Vec::as_slice).unwrap_or_default();
        let mut named = 0;
        for (own, value) in self.values.iter().zip(picks).filter(|(own, _)| !own.is_empty()) {
            if !own.contains(value) {
                return None;
            }
            named += 1;
        }
        (self.rank > 0 && suits > 0).then_some((self.rank, named, suits, head, std::cmp::Reverse(self.strange)))
    }
}

/// Whether a fit is a man's (`true`) or a woman's (`false`), when it says.
fn man(f: &Fit) -> Option<bool> {
    match f.shape.as_str() {
        "" => f.female.then_some(false),
        shape if fit::mens(shape) => Some(true),
        _ => Some(false),
    }
}

/// How well something that names the bodies `own` suits a version that fits
/// `version` on the worn body, 0 for not at all. Of a version cut for
/// several bodies the worn one counts, of one that names none the body.
fn suits(own: &[Fit], version: &[Fit], body: &Body) -> u8 {
    if own.is_empty() {
        return 1;
    }
    let on_man = body.shapes.iter().any(|s| s == fit::MALE);
    if version.is_empty() {
        let Some(brand) = body.brand else {
            return 0;
        };
        let worn = |f: &Fit| match f.brand {
            Some(b) if b != brand => 0,
            _ if man(f).is_some_and(|m| m != on_man) => 0,
            _ if body.shapes.contains(&f.shape) => 3,
            Some(_) if f.shape.is_empty() => 2,
            _ => 0,
        };
        return own.iter().map(worn).max().unwrap_or(0);
    }
    let worn = |v: &&Fit| body.brand.is_some_and(|b| wears(v, b, &body.shapes).is_some());
    let mut fitting: Vec<&Fit> = version.iter().filter(worn).collect();
    if fitting.is_empty() {
        fitting = version.iter().collect();
    }
    let pair = |f: &Fit, v: &Fit| -> u8 {
        if f.brand != v.brand {
            return 0;
        }
        match (man(f), man(v)) {
            (Some(own), Some(theirs)) if own != theirs => return 0,
            (Some(own), None) if own != on_man => return 0,
            _ => {}
        }
        if f.shape == v.shape {
            if f.female == v.female { 5 } else { 4 }
        } else if f.shape.is_empty() || (v.shape.is_empty() && body.shapes.contains(&f.shape)) {
            3
        } else {
            0
        }
    };
    let best = |f: &Fit| fitting.iter().map(|v| pair(f, v)).max().unwrap_or(0);
    own.iter().map(best).max().unwrap_or(0)
}

/// How exactly a fit suits the worn body: the place of its shape among the
/// body's (add-ons first), the brand alone after them; `None` for another
/// brand or a shape the body does not wear.
pub(super) fn wears(f: &Fit, brand: Brand, shapes: &[String]) -> Option<usize> {
    if f.brand.is_some_and(|b| b != brand) {
        return None;
    }
    if f.shape.is_empty() {
        return f.brand.map(|_| shapes.len());
    }
    shapes.iter().position(|s| *s == f.shape)
}

/// The place in the card of the version the choice leads to.
fn member_of(group: &Group, choice: &Choice) -> Option<usize> {
    if group.rows.is_empty() {
        return (group.members.len() == 1).then_some(0);
    }
    let worn = version(group, &choice.picks)?;
    group.members.iter().position(|m| *m == worn)
}

/// The HUDs that go on with a choice: those the user picked, else the one
/// for the version (`hud_for`).
pub fn huds_on(group: &Group, choice: &Choice, body: &Body) -> Vec<Uuid> {
    if choice.follow_huds {
        return hud_for(group, member_of(group, choice), body).into_iter().collect();
    }
    choice.huds.iter().copied().filter(|h| group.huds.contains(h)).collect()
}

/// The HUD that goes on by itself with a version, while none is picked with
/// any: the only one that is for it; of several the only one that names its
/// body or one of its values, for the others are for any version.
pub(super) fn hud_for(group: &Group, member: Option<usize>, body: &Body) -> Option<Uuid> {
    let all: Vec<(usize, Uuid)> = group.huds.iter().copied().enumerate().collect();
    let own: Vec<(usize, Uuid)> = all.into_iter().filter(|(_, h)| !group.spare_huds.contains(h)).collect();
    if member.is_none() && !(group.rows.is_empty() || own.len() == 1) {
        return None;
    }
    let mut fitting: Vec<(Score, Uuid)> = Vec::new();
    for (at, hud) in own {
        let purpose = group.hud_purposes.get(at).cloned().unwrap_or_default();
        fitting.extend(purpose.score(group, member, body).map(|score| (score, hud)));
    }
    let exact = |((_, named, suits, ..), _): &&(Score, Uuid)| *named > 0 || *suits > 3;
    let named: Vec<&(Score, Uuid)> = fitting.iter().filter(exact).collect();
    match (&fitting[..], &named[..]) {
        ([(_, hud)], _) | (_, [(_, hud)]) => Some(*hud),
        _ => None,
    }
}

/// The alphas for the version worn (its place in the card): the one whose
/// words fit the piece best, then the one that names most of its values,
/// then the one cut for its body and shape before one for the body, that
/// before one for all, then the one that names the worn head. Alphas for one part of the body each ("Upper",
/// "Lower") go on together, where they hide all the piece covers or no
/// alpha hides it whole. One the user drew for the card goes on instead
/// of them all, or before them (`drawn_alphas`).
pub(super) fn alphas_for(group: &Group, member: Option<usize>, body: &Body) -> Vec<Uuid> {
    match drawn_alphas::worn_with(&group.drawn, &group.rows, body) {
        Some((mut drawn, beside)) => {
            if beside {
                drawn.extend(product_alphas(group, member, body));
            }
            drawn
        }
        None => product_alphas(group, member, body),
    }
}

fn product_alphas(group: &Group, member: Option<usize>, body: &Body) -> Vec<Uuid> {
    let mut whole: Option<(Score, Uuid)> = None;
    let mut parts: Vec<(u8, Score, Uuid)> = Vec::new();
    for (at, id) in group.alphas.iter().enumerate() {
        if drawn_alphas::is_drawn(group, *id) {
            continue;
        }
        let purpose = group.alpha_purposes.get(at).cloned().unwrap_or_default();
        let Some(score) = purpose.score(group, member, body) else {
            continue;
        };
        if purpose.areas == 0 {
            if whole.is_none_or(|(known, _)| score > known) {
                whole = Some((score, *id));
            }
            continue;
        }
        match parts.iter_mut().find(|(areas, ..)| *areas == purpose.areas) {
            Some(known) if score > known.1 => *known = (purpose.areas, score, *id),
            Some(_) => {}
            None => parts.push((purpose.areas, score, *id)),
        }
    }
    let hidden = parts.iter().fold(0, |all, (areas, ..)| all | areas);
    let full = pieces::hides(hidden, group.covers);
    match whole {
        Some(((rank, ..), id)) if !full || parts.iter().any(|(_, score, _)| score.0 < rank) => vec![id],
        None | Some(_) => parts.into_iter().map(|(.., id)| id).collect(),
    }
}
