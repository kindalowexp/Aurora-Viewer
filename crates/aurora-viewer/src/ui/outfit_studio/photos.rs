//! Photos in one go (Aurora's own): how many worn pieces show no picture on
//! their cards (`missing`, which the top bar reads at every frame for its
//! camera button), and the run that photographs them one after another
//! (`start`, `Request::PhotoAll`): the app frames each piece in the photo
//! mode as a single photo does, takes its photo once the camera has come to
//! rest and moves on (`world::outfit_studio::photo_batch`, `photo.rs`).
//!
//! A piece shows no picture when it has neither a photo taken in the
//! Studio, nor an inventory picture, nor a product picture: what
//! `item_picture` would show, loaded or not, read with the pictures
//! module's own rules (`pictures::Pictures`). The window's `Pictures` lives
//! in `State`, which `missing` cannot reach, so the count keeps its own,
//! asked only about the worn pieces: it reads the inventory once per change,
//! as the window's does, and keeps its answers in between.

use super::*;
use std::cell::RefCell;
use std::time::Instant;

/// The places whose pieces are photographed, in the order the run frames
/// them: the head, the chest, the legs, then the whole body (the framing of
/// each place, `app::outfit_studio`), so that the camera moves little from
/// one photo to the next. The Body (base), the alphas and the HUDs are left
/// out: the body is in every photo, an alpha shows as nothing, and a HUD is
/// never on the avatar (a photo never shows the interface).
const ORDER: [Place; 9] = [
    Place::Hair,
    Place::Top,
    Place::Jewelry,
    Place::Bottom,
    Place::Stockings,
    Place::Shoes,
    Place::Dress,
    Place::Underwear,
    Place::Accessories,
];

thread_local! {
    /// The pictures of the worn pieces, as the cards find them: kept from
    /// frame to frame (`Pictures::update` reads the inventory again only
    /// once it changed).
    static PICTURES: RefCell<Pictures> = RefCell::new(Pictures::default());
}

/// How many worn pieces can be photographed and show no picture: what the
/// run would go through (`start`). Cheap enough for every frame: a few
/// lookups for each worn piece.
pub(super) fn missing(view: &View) -> usize {
    PICTURES.with_borrow_mut(|pictures| unpictured(view, pictures).len())
}

/// Starts the photos in one go through every worn piece without a picture;
/// says so instead when there is none, or while a photo is being taken.
pub(super) fn start(view: &View, out: &mut Out) {
    if view.pics.photo_busy {
        out.message = Some((aurora_i18n::tr!("outfit-studio-photo-taking").to_string(), false));
        return;
    }
    let pieces = PICTURES.with_borrow_mut(|pictures| unpictured(view, pictures));
    if pieces.is_empty() {
        out.message = Some((aurora_i18n::tr!("outfit-studio-photos-none").to_string(), false));
        return;
    }
    out.requests.push(Request::PhotoAll(pieces));
}

/// The worn pieces whose cards show no picture and that a photo can show:
/// on a place of `ORDER`, an attachment only once it is on its point (one
/// still on its way shows nothing yet), the viewer's bridge left out; each
/// once, with the place that frames it, in the run's order and, within a
/// place, in the order they were put on.
fn unpictured(view: &View, pictures: &mut Pictures) -> Vec<(Uuid, Place)> {
    pictures.update(view.inv(), Instant::now());
    let mut seen: HashSet<Uuid> = HashSet::new();
    let mut found: Vec<(usize, Uuid, Place)> = view
        .worn
        .iter()
        .map(|w| w.item)
        .filter(|id| !view.pinned.contains(id) && !has_picture(view, pictures, *id) && seen.insert(*id))
        .filter(|id| {
            view.outfit
                .info(*id)
                .is_some_and(|it| !it.is_attachment() || view.points.contains_key(id))
        })
        .filter_map(|id| {
            let place = view.placed(id)?.place;
            ORDER.iter().position(|p| *p == place).map(|rank| (rank, id, place))
        })
        .collect();
    // stable: the order they were put on stays within a place
    found.sort_by_key(|(rank, _, _)| *rank);
    found.into_iter().map(|(_, id, place)| (id, place)).collect()
}

/// The card of `id` shows a picture (`item_picture`): one taken in the
/// Studio, its inventory picture or its product's, loaded or not.
fn has_picture(view: &View, pictures: &mut Pictures, id: Uuid) -> bool {
    view.pics.photos.contains_key(&id) || view.pics.on_disk.contains(&id) || pictures.of_item(view.inv(), id, view.textures).is_some()
}
