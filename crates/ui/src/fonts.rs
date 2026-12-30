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
        let mut defs = Self::bundled().clone();
        Self::add(&mut defs);
        defs
    }

    pub fn bundled() -> &'static FontDefinitions {
        static DEFS: OnceLock<FontDefinitions> = OnceLock::new();
        DEFS.get_or_init(Self::build_bundled)
    }

    fn build_bundled() -> FontDefinitions {
        let mut defs = FontDefinitions::default();
        let regular = defs.families[&FontFamily::Proportional].clone();
        defs.families
            .insert(FontFamily::Name(SEMIBOLD.into()), regular);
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

    fn add(defs: &mut FontDefinitions) {
        let mut collection = Self::installed();
        if let Some(((reg_blob, reg_index), (semi_blob, semi_index))) =
            Self::found_pair(&mut collection)
        {
            let faces = [
                (
                    "system",
                    reg_blob,
                    reg_index,
                    400.0,
                    FontFamily::Proportional,
                ),
                (
                    "system semibold",
                    semi_blob,
                    semi_index,
                    600.0,
                    FontFamily::Name(SEMIBOLD.into()),
                ),
            ];
            for (name, blob, index, weight, family) in faces {
                defs.font_data
                    .insert(name.into(), Self::face(&blob, index, weight));
                defs.families
                    .entry(family)
                    .or_default()
                    .insert(0, name.into());
            }
        }
    }

    fn installed() -> Collection {
        #[cfg(feature = "kittest")]
        if let Some(file) = std::env::var_os("PRW_TEST_FONT") {
            return Self::only(&file);
        }
        Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        })
    }

    #[cfg(feature = "kittest")]
    fn only(file: &std::ffi::OsStr) -> Collection {
        let mut one = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        one.load_fonts_from_paths([file]);
        let names: Vec<String> = one.family_names().map(String::from).collect();
        let families: Vec<_> = names
            .iter()
            .filter_map(|name| one.family_id(name))
            .collect();
        assert!(!families.is_empty(), "PRW_TEST_FONT names a font file");
        one.set_generic_families(GenericFamily::SystemUi, families.into_iter());
        one
    }

    fn find_weight(
        collection: &mut Collection,
        cache: &mut SourceCache,
        weight: FontWeight,
    ) -> Option<(Blob, u32)> {
        let mut found = None;
        let mut query = collection.query(cache);
        query.set_families([QueryFamily::Generic(GenericFamily::SystemUi)]);
        query.set_attributes(Attributes {
            weight,
            ..Default::default()
        });
        query.matches_with(|f| {
            found = Some((f.blob.clone().into_raw_parts().0, f.index));
            QueryStatus::Stop
        });
        found
    }

    pub fn found_pair(collection: &mut Collection) -> Option<((Blob, u32), (Blob, u32))> {
        let mut cache = SourceCache::default();
        let regular = Self::find_weight(collection, &mut cache, FontWeight::NORMAL)?;
        let semibold = Self::find_weight(collection, &mut cache, FontWeight::SEMI_BOLD)
            .or_else(|| Self::find_weight(collection, &mut cache, FontWeight::BOLD))
            .unwrap_or_else(|| (Arc::clone(&regular.0), regular.1));
        Some((regular, semibold))
    }
}
