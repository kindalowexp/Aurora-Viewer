//! Which saved look the Looks tab marks "Worn" (Outfit Studio, Aurora's
//! own): the one look the worn outfit is, recognised as the middle of the
//! Studio recognises it (`model::spotlight::matching_look`), so that two
//! looks sharing pieces never both say "Worn"; a look worn whole inside a
//! bigger outfit says "All of it on" instead (`model::worn_look`). Finding
//! the look reads every look's links, so it is found again only when the
//! worn items or the Studio's data change, and at most every `FRESH` while
//! only the inventory does.

use super::*;
use crate::world::outfit_studio::worn_look as worn_model;
use std::time::{Duration, Instant};

/// The look is found again at most this often while only the inventory
/// changes: it changes in bursts while it loads, and a look's own links
/// change with it ("Update with what I wear").
const FRESH: Duration = Duration::from_secs(1);

/// The saved look the worn outfit is, with what it was found for.
#[derive(Default)]
pub(super) struct WornLook {
    /// The worn items, the data's revision and the inventory's generation
    /// it was found for, and when.
    key: Option<(HashSet<Uuid>, u64, u64, Instant)>,
    look: Option<Uuid>,
}

impl WornLook {
    /// The saved look the worn outfit is, as last found (`refresh`).
    pub(super) fn look(&self) -> Option<Uuid> {
        self.look
    }

    /// Finds the look again when the worn items or the Studio's data
    /// changed, and at most every `FRESH` while only the inventory did, the
    /// frame asked for again when the wait is over.
    pub(super) fn refresh(&mut self, ctx: &egui::Context, view: &View) {
        let generation = view.inv().generation;
        let revision = view.world.outfit_studio.revision();
        let now = Instant::now();
        if let Some((worn, found_revision, found_generation, at)) = &self.key
            && worn == view.worn_set
            && *found_revision == revision
        {
            if *found_generation == generation {
                return;
            }
            let waited = now.saturating_duration_since(*at);
            if waited < FRESH {
                ctx.request_repaint_after(FRESH - waited);
                return;
            }
        }
        self.look = find(view);
        self.key = Some((view.worn_set.clone(), revision, generation, now));
    }
}

/// The saved look of My Outfits the worn outfit is: each look read as its
/// card reads it (`inventory::outfit_contents`), and what a look may hold
/// without its being worn (the body, alphas, HUDs, the bridge) as the
/// middle's summary leaves it out.
fn find(view: &View) -> Option<Uuid> {
    let pieces = worn_model::pieces(view.places(), view.own());
    if pieces.is_empty() {
        return None;
    }
    let inv = view.inv();
    let looks: Vec<(Uuid, Vec<Uuid>)> = super::looks(inv)
        .into_iter()
        .map(|(folder, _)| (folder, studio_inv::outfit_contents(inv, folder)))
        .collect();
    worn_model::outfit_look(&looks, appearance::base(inv), &pieces, |id| {
        view.pinned.contains(&id)
            || view.worn_set.contains(&id)
            || view
                .info(id)
                .is_none_or(|it| matches!(board::place_of(view.data, &it, None).0, Place::Body | Place::Alpha | Place::Hud))
    })
}
