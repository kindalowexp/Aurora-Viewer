//! What the wardrobe shows of its items (Outfit Studio, Aurora's own): a
//! place or a category, the favourites, what is worn or was never worn, what
//! fits the worn body. Each part that is set narrows the others, so "Shoes"
//! with "Favorites" shows the favourite shoes; the drawing and the choosing
//! are the bar's (`filters`).

use super::*;
use model::fit::Brand;

/// The wardrobe's filter; the default shows everything.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Filter {
    /// The place or the category chosen in the places menu.
    pub kind: Option<Kind>,
    pub favorites: bool,
    pub worn: Option<Wear>,
    /// Made for this body, the worn one, or for no body in particular
    /// (`fit::fits`).
    pub fits: Option<Brand>,
    /// Only what the wardrobe leaves out otherwise.
    pub left_out: Option<LeftOut>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Place(Place),
    Category(CategoryId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wear {
    /// Worn now.
    Worn,
    /// Never seen coming on since Aurora counts what is worn, and not worn
    /// now; a card of versions once none of them was (`variants::cards`).
    Never,
}

/// What every other filter leaves out, shown alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LeftOut {
    /// The objects left out as probably furniture (`furniture`).
    Furniture,
    /// The boxes and unpackers whose product is unpacked, while "Show
    /// unpackers" is off (`unpack`).
    Unpackers,
}

/// One quick filter of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Quick {
    /// Everything again, the place and the category included.
    All,
    Favorites,
    Wear(Wear),
    Fits(Brand),
    LeftOut(LeftOut),
}

impl Filter {
    pub fn category(id: CategoryId) -> Self {
        Self {
            kind: Some(Kind::Category(id)),
            ..Default::default()
        }
    }

    pub fn wear(wear: Wear) -> Self {
        Self {
            worn: Some(wear),
            ..Default::default()
        }
    }

    pub fn left_out(what: LeftOut) -> Self {
        Self {
            left_out: Some(what),
            ..Default::default()
        }
    }

    /// Whether anything is left out by the user's choice.
    pub fn any(&self) -> bool {
        *self != Self::default()
    }

    /// Whether a quick filter is lit.
    pub fn on(&self, quick: Quick) -> bool {
        match quick {
            Quick::All => !self.any(),
            Quick::Favorites => self.favorites,
            Quick::Wear(wear) => self.worn == Some(wear),
            Quick::Fits(body) => self.fits == Some(body),
            Quick::LeftOut(what) => self.left_out == Some(what),
        }
    }

    /// A click on a quick filter: turned on beside those that are, or off
    /// again. "Worn" and "Not worn yet" take each other's place; what the
    /// wardrobe leaves out is shown alone, and any other filter leaves it.
    pub fn toggle(&mut self, quick: Quick) {
        let on = !self.on(quick);
        match quick {
            Quick::All => *self = Self::default(),
            Quick::Favorites => self.favorites = on,
            Quick::Wear(wear) => self.worn = on.then_some(wear),
            Quick::Fits(body) => self.fits = on.then_some(body),
            Quick::LeftOut(what) => {
                *self = Self {
                    left_out: on.then_some(what),
                    ..Default::default()
                }
            }
        }
        if !matches!(quick, Quick::LeftOut(_)) {
            self.left_out = None;
        }
    }

    /// The place or the category chosen, none for all of them.
    pub fn choose(&mut self, kind: Option<Kind>) {
        if kind.is_some() {
            self.left_out = None;
        }
        self.kind = kind;
    }

    /// What a shuffle keeps to: the favourites and the category, not a
    /// place, which it goes through all of, nor what is worn.
    pub fn for_shuffle(&self) -> Self {
        Self {
            kind: self.kind.clone().filter(|k| matches!(k, Kind::Category(_))),
            favorites: self.favorites,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(place: Place) -> Filter {
        Filter {
            kind: Some(Kind::Place(place)),
            ..Default::default()
        }
    }

    #[test]
    fn filters_add_up() {
        let mut f = Filter::default();
        assert!(f.on(Quick::All) && !f.any());
        f.choose(Some(Kind::Place(Place::Shoes)));
        f.toggle(Quick::Favorites);
        f.toggle(Quick::Fits(Brand::Reborn));
        assert_eq!(f.kind, Some(Kind::Place(Place::Shoes)));
        assert!(f.favorites && f.fits == Some(Brand::Reborn));
        assert!(!f.on(Quick::All));
        // off again, the others kept
        f.toggle(Quick::Favorites);
        assert!(!f.favorites && f.fits.is_some() && f.kind.is_some());
        f.toggle(Quick::All);
        assert_eq!(f, Filter::default());
    }

    #[test]
    fn worn_and_never_worn_take_turns() {
        let mut f = Filter::default();
        f.toggle(Quick::Wear(Wear::Worn));
        f.toggle(Quick::Wear(Wear::Never));
        assert_eq!(f, Filter::wear(Wear::Never));
        f.toggle(Quick::Wear(Wear::Never));
        assert!(!f.any());
    }

    #[test]
    fn what_is_left_out_is_shown_alone() {
        let mut f = place(Place::Hair);
        f.toggle(Quick::Favorites);
        f.toggle(Quick::LeftOut(LeftOut::Unpackers));
        assert_eq!(f, Filter::left_out(LeftOut::Unpackers));
        f.toggle(Quick::LeftOut(LeftOut::Furniture));
        assert_eq!(f, Filter::left_out(LeftOut::Furniture));
        // any other filter goes back to the clothes
        let mut g = f.clone();
        g.toggle(Quick::Favorites);
        assert!(g.favorites && g.left_out.is_none());
        f.choose(Some(Kind::Place(Place::Hair)));
        assert_eq!(f, place(Place::Hair));
        f.toggle(Quick::LeftOut(LeftOut::Furniture));
        f.choose(None);
        assert_eq!(f, Filter::left_out(LeftOut::Furniture), "every place leaves it as it is");
    }

    #[test]
    fn a_shuffle_keeps_the_category_and_the_favorites() {
        let mut f = Filter::category("party".into());
        f.toggle(Quick::Favorites);
        f.toggle(Quick::Wear(Wear::Never));
        let kept = f.for_shuffle();
        assert_eq!(kept.kind, Some(Kind::Category("party".into())));
        assert!(kept.favorites && kept.worn.is_none());
        assert!(!place(Place::Hair).for_shuffle().any());
    }
}
