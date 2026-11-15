// The window's type: the system's own UI font, as native apps use it (San Francisco on macOS, Segoe UI on Windows,
// the desktop's on Linux), found through fontique as egui's own system font provider does, so nothing names a
// system's path. It is a variable font: one file gives the body (weight 400), the titles (600) and the big numbers
// (600 at a display size). The monospace for hashes is the system's too. Without them egui's own fonts stand in.
use eframe::egui::{
    epaint::text::VariationCoords, Context, FontData, FontDefinitions, FontFamily, FontTweak,
};
use fontique::{
    Attributes, Collection, CollectionOptions, FontWeight, GenericFamily, QueryFamily, QueryStatus,
    SourceCache,
};
use std::sync::Arc;

/// The semibold family, for titles and figures
pub const SEMIBOLD: &str = "semibold";
/// The semibold family drawn at a display size, for big numbers
pub const DISPLAY: &str = "display";

/// The monospace faces to try, in order, by system
const MONO: [&str; 6] = [
    "SF Mono",
    "Menlo",
    "Cascadia Mono",
    "Consolas",
    "DejaVu Sans Mono",
    "Liberation Mono",
];

/// A font file found on the system: its bytes, shared, and its index in a collection
type Found = (eframe::egui::epaint::text::Blob, u32);

fn find(
    c: &mut Collection,
    cache: &mut SourceCache,
    families: &[QueryFamily<'_>],
) -> Option<Found> {
    let mut found = None;
    let mut q = c.query(cache);
    q.set_families(families.iter().cloned());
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
    Arc::new(FontData::from_blob(blob.clone(), *index).tweak(FontTweak {
        coords: VariationCoords::new([(b"wght", weight), (b"opsz", optical)]),
        ..Default::default()
    }))
}

/// The window's fonts
pub struct Fonts;

impl Fonts {
    /// Puts the system's fonts first in every family, egui's own after them for what they lack
    pub fn install(ctx: &Context) {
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
        ctx.set_fonts(defs);
    }
}
