//! The system's fonts for text that is drawn into pictures. Everything on screen uses Slint's.

use std::sync::OnceLock;

use ab_glyph::{FontArc, FontVec};
use fontique::{Collection, CollectionOptions, FontWeight, GenericFamily, QueryFont};

/// More only help with characters the first ones lack.
const MOST: usize = 8;

/// Bold sans-serif fonts, best first. Empty if the system has none that can be drawn. Reading them
/// takes a moment the first time.
pub fn bold_sans() -> &'static [FontArc] {
    static FONTS: OnceLock<Vec<FontArc>> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        let mut source_cache = fontique::SourceCache::default();
        let mut query = collection.query(&mut source_cache);
        query.set_families([
            fontique::QueryFamily::Generic(GenericFamily::SansSerif),
            fontique::QueryFamily::Generic(GenericFamily::SystemUi),
        ]);
        query.set_attributes(fontique::Attributes {
            weight: FontWeight::BOLD,
            ..Default::default()
        });
        let mut found = Vec::new();
        query.matches_with(|font: &QueryFont| {
            let bytes = font.blob.data().to_vec();
            if let Ok(font) = FontVec::try_from_vec_and_index(bytes, font.index) {
                found.push(FontArc::new(font));
            }
            if found.len() < MOST {
                fontique::QueryStatus::Continue
            } else {
                fontique::QueryStatus::Stop
            }
        });
        found
    })
}
