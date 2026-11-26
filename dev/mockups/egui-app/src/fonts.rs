use eframe::egui::{Context, FontDefinitions, FontFamily, FontId};

const SEMIBOLD: &str = "semibold";

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn install(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut semibold = defs.families[&FontFamily::Proportional].clone();
    #[cfg(not(target_arch = "wasm32"))]
    system::add(&mut defs, &mut semibold);
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    ctx.set_fonts(defs);
}

#[cfg(not(target_arch = "wasm32"))]
mod system {
    use eframe::egui::{
        epaint::text::{Blob, VariationCoords},
        FontData, FontDefinitions, FontFamily, FontTweak,
    };
    use fontique::{
        Attributes, Collection, CollectionOptions, FontWeight, GenericFamily, QueryFamily,
        QueryStatus, SourceCache,
    };
    use std::sync::Arc;

    fn face(blob: &Blob, index: u32, weight: f32) -> Arc<FontData> {
        Arc::new(FontData::from_blob(blob.clone(), index).tweak(FontTweak {
            coords: VariationCoords::new([(b"wght", weight), (b"opsz", 14.0)]),
            ..Default::default()
        }))
    }

    pub fn add(defs: &mut FontDefinitions, semibold: &mut Vec<String>) {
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
                .insert("system".into(), face(&blob, index, 400.0));
            defs.font_data
                .insert("system semibold".into(), face(&blob, index, 600.0));
            defs.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "system".into());
            semibold.insert(0, "system semibold".into());
        }
    }
}
