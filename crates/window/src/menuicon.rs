use crate::icon::{AppIcon, IconError};
pub use prw_answers::panel::{Badge, IconLook};
use std::fmt::Write as _;
use std::sync::{Mutex, OnceLock};

struct CachedIcon {
    look: IconLook,
    ink: Ink,
    side: u32,
    rgba: Vec<u8>,
}

static CACHE: OnceLock<Mutex<Vec<CachedIcon>>> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ink {
    #[default]
    Dark,
    Light,
}

pub struct MenuIcon;

const RED: &str = "#e6544a";
const GREY: &str = "0.45";
const BADGE_RING: &str = r#"<circle cx="80" cy="80" r="23"/>"#;
const DOT_RING: &str = r#"<circle cx="86" cy="12" r="14.5"/>"#;

impl MenuIcon {
    pub const SIDE: u32 = 36;

    pub fn template(look: &IconLook) -> bool {
        look.badge.is_none() && !look.dot
    }

    pub fn svg(look: &IconLook, ink: Ink) -> String {
        let colour = match (Self::template(look), ink) {
            (true, _) | (_, Ink::Dark) => "#000000",
            (_, Ink::Light) => "#ffffff",
        };
        let opacity = if look.grey { GREY } else { "1" };
        let mut rings = String::new();
        if look.badge.is_some() {
            rings.push_str(BADGE_RING);
        }
        if look.dot {
            rings.push_str(DOT_RING);
        }
        let mut marks = String::new();
        if look.badge == Some(Badge::Off) {
            let _ = write!(
                marks,
                r##"<circle cx="80" cy="80" r="20" fill="{RED}"/><path d="M80 68 L80 78" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" fill="none"/><path d="M71.955 73.998 A11 11 0 1 0 87.502 73.455" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" fill="none"/>"##
            );
        }
        if look.dot {
            let _ = write!(marks, r#"<circle cx="86" cy="12" r="12" fill="{RED}"/>"#);
        }
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><defs><mask id="ring" maskUnits="userSpaceOnUse" x="0" y="0" width="18" height="18"><rect width="18" height="18" fill="white"/><g transform="scale(0.18)" fill="black">{rings}</g></mask></defs><g mask="url(#ring)" opacity="{opacity}"><g transform="translate(1.5 1.5) scale(0.15)" fill="none" stroke="{colour}" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"><circle cx="28" cy="20" r="9"/><circle cx="28" cy="80" r="9"/><circle cx="72" cy="80" r="9"/><path d="M28 29 L28 71"/><path d="M72 71 L72 38 C72 26 66 20 56 20 L48 20"/><path d="M56 11 L47 20 L56 29"/></g></g><g transform="scale(0.18)">{marks}</g></svg>"#
        )
    }

    pub fn rgba(look: &IconLook, ink: Ink, side: u32) -> Result<Vec<u8>, IconError> {
        let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
        if let Ok(guard) = cache.lock() {
            if let Some(hit) = guard
                .iter()
                .find(|entry| entry.look == *look && entry.ink == ink && entry.side == side)
            {
                return Ok(hit.rgba.clone());
            }
        }
        let rgba = AppIcon::render_rgba(&Self::svg(look, ink), side)?;
        if let Ok(mut guard) = cache.lock() {
            guard.push(CachedIcon {
                look: *look,
                ink,
                side,
                rgba: rgba.clone(),
            });
        }
        Ok(rgba)
    }
}
