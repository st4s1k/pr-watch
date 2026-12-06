use eframe::egui::{
    epaint::text::VariationCoords, Context, FontData, FontDefinitions, FontFamily, FontTweak, Id,
};
use egui_system_font_provider::SystemFontProvider;
use fontique::{
    Attributes, Collection, CollectionOptions, FontWeight, GenericFamily, QueryFamily, QueryStatus,
    SourceCache,
};
use std::sync::{Arc, OnceLock};

pub use prw_ui::theme::SEMIBOLD;
pub const DISPLAY: &str = "display";

const SYSTEM_FALLBACK: &str = "board-window-system-fallback";

const MONO: [&str; 6] = [
    "SF Mono",
    "Menlo",
    "Cascadia Mono",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
];

const SYMBOLS: [(&str, &[u8]); 2] = [
    (
        "symbols",
        include_bytes!("../../../crates/window/assets/fonts/NotoSansSymbols.ttf"),
    ),
    (
        "symbols 2",
        include_bytes!("../../../crates/window/assets/fonts/NotoSansSymbols2-Regular.ttf"),
    ),
];

type Found = (eframe::egui::epaint::text::Blob, u32);

fn find(
    c: &mut Collection,
    cache: &mut SourceCache,
    families: &[QueryFamily<'_>],
) -> Option<Found> {
    let mut found = None;
    let mut q = c.query(cache);
    q.set_families(families.iter().copied());
    q.set_attributes(Attributes {
        weight: FontWeight::NORMAL,
        ..Default::default()
    });
    q.matches_with(|f| {
        found = Some((f.blob.clone().into_raw_parts().0, f.index));
        QueryStatus::Stop
    });
    found
}

fn face((blob, index): &Found, weight: f32, optical: f32) -> Arc<FontData> {
    Arc::new(
        FontData::from_blob(Arc::clone(blob), *index).tweak(FontTweak {
            coords: VariationCoords::new([(b"wght", weight), (b"opsz", optical)]),
            ..Default::default()
        }),
    )
}

fn build_definitions() -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut c = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: true,
    });
    let mut cache = SourceCache::default();
    let fallback = |defs: &FontDefinitions, family: FontFamily| {
        defs.families.get(&family).cloned().unwrap_or_default()
    };
    let proportional = fallback(&defs, FontFamily::Proportional);
    let mut semibold = proportional.clone();
    let mut display = proportional.clone();
    if let Some(ui) = find(
        &mut c,
        &mut cache,
        &[QueryFamily::Generic(GenericFamily::SystemUi)],
    ) {
        defs.font_data
            .insert("system".into(), face(&ui, 400.0, 14.0));
        defs.font_data
            .insert("system semibold".into(), face(&ui, 600.0, 14.0));
        defs.font_data
            .insert("system display".into(), face(&ui, 600.0, 28.0));
        if let Some(p) = defs.families.get_mut(&FontFamily::Proportional) {
            p.insert(0, "system".into());
        }
        semibold.insert(0, "system semibold".into());
        display.insert(0, "system display".into());
    }
    let named: Vec<QueryFamily<'_>> = MONO.iter().map(|n| QueryFamily::Named(n)).collect();
    if let Some(mono) = find(&mut c, &mut cache, &named) {
        defs.font_data
            .insert("system mono".into(), face(&mono, 400.0, 12.0));
        if let Some(m) = defs.families.get_mut(&FontFamily::Monospace) {
            m.insert(0, "system mono".into());
        }
    }
    defs.families
        .insert(FontFamily::Name(SEMIBOLD.into()), semibold);
    defs.families
        .insert(FontFamily::Name(DISPLAY.into()), display);
    let families = [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name(SEMIBOLD.into()),
        FontFamily::Name(DISPLAY.into()),
    ];
    for (name, bytes) in SYMBOLS {
        defs.font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        for family in &families {
            defs.families
                .entry(family.clone())
                .or_default()
                .push(name.into());
        }
    }
    defs
}

pub struct Fonts;

impl Fonts {
    pub fn definitions() -> &'static FontDefinitions {
        static DEFS: OnceLock<FontDefinitions> = OnceLock::new();
        DEFS.get_or_init(build_definitions)
    }

    pub fn install(ctx: &Context) {
        ctx.set_fonts(Self::definitions().clone());
    }

    pub fn attach_system_fallback(ctx: &Context) {
        let done = Id::unique(SYSTEM_FALLBACK);
        if ctx.data(|d| d.get_temp::<bool>(done)).is_none() {
            ctx.add_font_provider(Arc::new(SystemFontProvider::new()));
            ctx.data_mut(|d| d.insert_temp(done, true));
        }
    }

    pub fn has_system_fallback(ctx: &Context) -> bool {
        ctx.data(|d| d.get_temp::<bool>(Id::unique(SYSTEM_FALLBACK)))
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[path = "tests/fonts.rs"]
mod tests;
