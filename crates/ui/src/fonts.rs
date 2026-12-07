use crate::theme::SEMIBOLD;
use egui::{
    epaint::text::{Blob, VariationCoords},
    Context, FontData, FontDefinitions, FontFamily, FontTweak,
};
use fontique::{
    Attributes, Collection, CollectionOptions, FontWeight, GenericFamily, QueryFamily, QueryStatus,
    SourceCache,
};
use std::sync::{Arc, OnceLock};

pub struct SystemFont;

impl SystemFont {
    fn face(blob: &Blob, index: u32, weight: f32) -> Arc<FontData> {
        Arc::new(
            FontData::from_blob(Arc::clone(blob), index).tweak(FontTweak {
                coords: VariationCoords::new([(b"wght", weight), (b"opsz", 14.0)]),
                ..Default::default()
            }),
        )
    }

    pub fn definitions() -> &'static FontDefinitions {
        static DEFS: OnceLock<FontDefinitions> = OnceLock::new();
        DEFS.get_or_init(Self::build_definitions)
    }

    fn build_definitions() -> FontDefinitions {
        let mut defs = FontDefinitions::default();
        let mut semibold = defs.families[&FontFamily::Proportional].clone();
        Self::add(&mut defs, &mut semibold);
        defs.families
            .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
        Self::add_symbols(&mut defs);
        defs
    }

    pub fn install(ctx: &Context) {
        ctx.set_fonts(Self::definitions().clone());
    }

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
        let families = [
            FontFamily::Proportional,
            FontFamily::Monospace,
            FontFamily::Name(SEMIBOLD.into()),
        ];
        for (name, bytes) in faces {
            defs.font_data
                .insert(name.into(), Arc::new(FontData::from_static(bytes)));
            for family in &families {
                defs.families
                    .entry(family.clone())
                    .or_default()
                    .push(name.into());
            }
        }
    }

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
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "system".into());
            semibold.insert(0, "system semibold".into());
        }
    }
}
