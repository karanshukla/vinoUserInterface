//! The overlay's fonts: Inter, then whatever the system has for a script
//! Inter's Latin subset lacks. Captions can be in any language, unlike a
//! window's own words.

use std::sync::{Mutex, PoisonError};

use egui::epaint::text::{
    FallbackRequest, FontInsert, FontPriority, FontProvider, InsertFontFamily,
};
use egui::{FontData, FontDefinitions};
use fontdb::{Database, FaceInfo, ID, Style, Weight};
use skrifa::{FontRef, MetadataProvider};

use crate::theme;

/// egui's stock text font. It covers Greek and Cyrillic, but only in a light
/// weight, so here it comes after the system's fonts.
const STOCK: &str = "Ubuntu-Light";

/// Tried first, in this order, before any other sans that has the character.
const PREFERRED: [&str; 7] = [
    "Inter",
    "Noto Sans",
    "Adwaita Sans",
    "Cantarell",
    "Ubuntu",
    "DejaVu Sans",
    "Liberation Sans",
];

/// The theme's fonts without [`STOCK`], which [`SystemFonts`] gives back last.
pub(super) fn definitions() -> FontDefinitions {
    let mut fonts = theme::fonts();
    for chain in fonts.families.values_mut() {
        chain.retain(|name| name != STOCK);
    }
    fonts
}

/// Reads the system's fonts the first time a character needs one: most
/// sessions never do.
#[derive(Default)]
pub(super) struct SystemFonts(Mutex<Option<Database>>);

impl FontProvider for SystemFonts {
    fn font_for(&self, request: &FallbackRequest<'_>) -> Option<FontInsert> {
        let wanted = request.cluster.chars().next()?;
        let mut fonts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let fonts = fonts.get_or_insert_with(|| {
            let mut fonts = Database::new();
            fonts.load_system_fonts();
            fonts
        });
        let (name, data) = system_font(fonts, wanted).or_else(|| stock_font(wanted))?;
        let family = InsertFontFamily {
            family: request.family.clone(),
            priority: FontPriority::Lowest,
        };
        Some(FontInsert::new(&name, data, vec![family]))
    }
}

fn system_font(fonts: &Database, wanted: char) -> Option<(String, FontData)> {
    let mut faces: Vec<&FaceInfo> = fonts
        .faces()
        .filter(|face| face.style == Style::Normal)
        .collect();
    faces.sort_by_cached_key(|face| rank(face));
    let id = faces
        .into_iter()
        .map(|face| face.id)
        .find(|id| has(fonts, *id, wanted))?;
    let (data, index) = fonts.with_face_data(id, |data, index| (data.to_vec(), index))?;
    let mut font = FontData::from_owned(data);
    font.index = index;
    Some((format!("system-{id}"), font))
}

/// Sorts the preferred families first, then any sans, then the rest, each
/// nearest to Medium first.
fn rank(face: &FaceInfo) -> (usize, bool, u16) {
    let names = || face.families.iter().map(|(name, _)| name.as_str());
    let preferred = PREFERRED
        .iter()
        .position(|name| names().any(|family| family == *name))
        .unwrap_or(PREFERRED.len());
    let sans = names().any(|family| family.contains("Sans"));
    (preferred, !sans, face.weight.0.abs_diff(Weight::MEDIUM.0))
}

fn has(fonts: &Database, id: ID, wanted: char) -> bool {
    fonts
        .with_face_data(id, |data, index| covers(data, index, wanted))
        .unwrap_or(false)
}

fn covers(data: &[u8], index: u32, wanted: char) -> bool {
    FontRef::from_index(data, index).is_ok_and(|font| font.charmap().map(wanted).is_some())
}

fn stock_font(wanted: char) -> Option<(String, FontData)> {
    let stock = FontDefinitions::default().font_data.remove(STOCK)?;
    covers((*stock.font).as_ref(), stock.index, wanted)
        .then(|| (STOCK.to_owned(), (*stock).clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_system_without_fonts_still_draws_greek_and_cyrillic() {
        let none = SystemFonts(Mutex::new(Some(Database::new())));
        let family = theme::medium();
        let ask = |cluster| {
            none.font_for(&FallbackRequest {
                cluster,
                family: &family,
            })
        };
        assert_eq!(ask("ж").map(|font| font.name).as_deref(), Some(STOCK));
        assert_eq!(ask("ω").map(|font| font.name).as_deref(), Some(STOCK));
        assert!(ask("語").is_none());
    }

    #[test]
    fn the_stock_font_is_not_ahead_of_the_systems() {
        for (family, chain) in definitions().families {
            assert!(!chain.iter().any(|name| name == STOCK), "{family:?}");
            assert!(!chain.is_empty(), "{family:?}");
        }
    }
}
