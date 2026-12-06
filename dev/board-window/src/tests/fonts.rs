use super::{Fonts, DISPLAY, SEMIBOLD};
use crate::Board;
use eframe::egui::{Context, FontFamily};

#[test]
fn definitions_cache_and_bundle_symbols() {
    let first = Fonts::definitions();
    let second = Fonts::definitions();
    assert!(std::ptr::eq(first, second));
    let families = [
        FontFamily::Proportional,
        FontFamily::Monospace,
        FontFamily::Name(SEMIBOLD.into()),
        FontFamily::Name(DISPLAY.into()),
    ];
    for name in ["symbols", "symbols 2"] {
        assert!(first.font_data.contains_key(name), "missing {name}");
        for family in &families {
            let list = first.families.get(family).expect("family present");
            assert!(
                list.iter().any(|entry| entry == name),
                "missing {name} in {family:?}"
            );
        }
    }
}

#[test]
fn set_up_attaches_no_system_fallback() {
    let ctx = Context::default();
    Board::set_up(&ctx);
    assert!(!Fonts::has_system_fallback(&ctx));
    Fonts::attach_system_fallback(&ctx);
    assert!(Fonts::has_system_fallback(&ctx));
}
