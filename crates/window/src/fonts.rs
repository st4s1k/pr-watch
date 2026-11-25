// The window's type: the system's own UI font (found through fontique, so no path is named), regular and semibold from
// the one variable font. egui's own fonts stay behind for what it lacks. Copied from dev/board-window/src/fonts.rs, trimmed.
use eframe::egui::{
    epaint::text::{Blob, VariationCoords},
    Context, FontData, FontDefinitions, FontFamily, FontTweak,
};
use fontique::{
    Attributes, Collection, CollectionOptions, FontWeight, GenericFamily, QueryFamily, QueryStatus,
    SourceCache,
};
use prw_ui::theme::SEMIBOLD;
use std::sync::Arc;

/// The system UI font, in its regular and semibold cuts
pub struct SystemFont;

impl SystemFont {
    fn face(blob: &Blob, index: u32, weight: f32) -> Arc<FontData> {
        Arc::new(FontData::from_blob(blob.clone(), index).tweak(FontTweak {
            coords: VariationCoords::new([(b"wght", weight), (b"opsz", 14.0)]),
            ..Default::default()
        }))
    }

    /// The system font first in the proportional family, plus a semibold family; egui's fonts stay behind
    pub fn install(ctx: &Context) {
        let mut defs = FontDefinitions::default();
        let mut semibold = defs.families[&FontFamily::Proportional].clone();
        Self::add(&mut defs, &mut semibold);
        defs.families
            .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
        Self::add_symbols(&mut defs);
        ctx.set_fonts(defs);
    }

    /// Noto Sans Symbols and Symbols 2 (SIL OFL, `assets/fonts/OFL.txt`) behind Hack in the monospace family: Claude
    /// Code's spinner and tool marks, which Hack lacks
    fn add_symbols(defs: &mut FontDefinitions) {
        let faces: [(&str, &'static [u8]); 2] = [
            (
                "symbols",
                include_bytes!("../assets/fonts/NotoSansSymbols.ttf"),
            ),
            (
                "symbols 2",
                include_bytes!("../assets/fonts/NotoSansSymbols2-Regular.ttf"),
            ),
        ];
        for (name, bytes) in faces {
            defs.font_data
                .insert(name.into(), Arc::new(FontData::from_static(bytes)));
            defs.families
                .get_mut(&FontFamily::Monospace)
                .unwrap()
                .push(name.into());
        }
    }

    /// Adds the system UI font to the proportional family and its semibold cut to `semibold`
    fn add(defs: &mut FontDefinitions, semibold: &mut Vec<String>) {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        let mut cache = SourceCache::default();
        let mut found = None;
        let mut query = collection.query(&mut cache);
        query.set_families([QueryFamily::Generic(GenericFamily::SystemUi)]);
        query.set_attributes(Attributes {
            weight: FontWeight::NORMAL,
            ..Default::default()
        });
        query.matches_with(|f| {
            found = Some((f.blob.clone().into_raw_parts().0, f.index));
            QueryStatus::Stop
        });
        if let Some((blob, index)) = found {
            defs.font_data
                .insert("system".into(), Self::face(&blob, index, 400.0));
            defs.font_data
                .insert("system semibold".into(), Self::face(&blob, index, 600.0));
            defs.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "system".into());
            semibold.insert(0, "system semibold".into());
        }
    }
}
