// The menu-bar icon: part 4's template glyph with the marks the Swift app's icon drew (its `menuBarIcon`, gone with part 36a), made as one SVG and
// rendered with resvg. A plain icon is a template image the menu bar tints. One with a badge (shut down) or a dot (a critical
// error) keeps its red in both menu-bar looks, so it draws its own glyph in the menu bar's text colour, with a ring cut out of
// the glyph round each mark. `prw` works out which marks stand (`Panel` of prw-cards); this only draws them.
use crate::icon::{AppIcon, IconError};
use serde::Deserialize;

/// What stands at the bottom right of the icon: shut down is a red power badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Badge {
    Off,
}

/// What `prw` says the icon shows: a badge, a red dot at the top right for a critical error, and grey for shut down, Manual
/// and no network.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct IconLook {
    pub badge: Option<Badge>,
    pub dot: bool,
    pub grey: bool,
}

/// The colour of the menu bar's text, which an icon with a mark draws its glyph in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ink {
    /// Black text, on a light menu bar.
    #[default]
    Dark,
    /// White text, on a dark menu bar.
    Light,
}

/// The menu-bar icon.
pub struct MenuIcon;

/// The red of a badge and of the dot.
const RED: &str = "#e6544a";
/// How much of its colour a greyed glyph keeps.
const GREY: &str = "0.45";
/// A ring cut out of the glyph round the badge and round the dot, in the 100 by 100 grid of the glyph.
const BADGE_RING: &str = r#"<circle cx="80" cy="80" r="23"/>"#;
const DOT_RING: &str = r#"<circle cx="86" cy="12" r="14.5"/>"#;

impl MenuIcon {
    /// Pixels on a side at 2x: the menu bar's 18 points.
    pub const SIDE: u32 = 36;

    /// Whether the menu bar tints it: a plain icon is a template, one with a mark keeps its colours.
    pub fn template(look: &IconLook) -> bool {
        look.badge.is_none() && !look.dot
    }

    /// The icon as an SVG on an 18 by 18 box, the glyph 15 wide at 1.5 from each edge, as the Swift icon draws it.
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
            marks.push_str(&format!(
                r##"<circle cx="80" cy="80" r="20" fill="{RED}"/><path d="M80 68 L80 78" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" fill="none"/><path d="M71.955 73.998 A11 11 0 1 0 87.502 73.455" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" fill="none"/>"##
            ));
        }
        if look.dot {
            marks.push_str(&format!(r#"<circle cx="86" cy="12" r="12" fill="{RED}"/>"#));
        }
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><defs><mask id="ring" maskUnits="userSpaceOnUse" x="0" y="0" width="18" height="18"><rect width="18" height="18" fill="white"/><g transform="scale(0.18)" fill="black">{rings}</g></mask></defs><g mask="url(#ring)" opacity="{opacity}"><g transform="translate(1.5 1.5) scale(0.15)" fill="none" stroke="{colour}" stroke-width="10" stroke-linecap="round" stroke-linejoin="round"><circle cx="28" cy="20" r="9"/><circle cx="28" cy="80" r="9"/><circle cx="72" cy="80" r="9"/><path d="M28 29 L28 71"/><path d="M72 71 L72 38 C72 26 66 20 56 20 L48 20"/><path d="M56 11 L47 20 L56 29"/></g></g><g transform="scale(0.18)">{marks}</g></svg>"#
        )
    }

    /// The icon's pixels, `side` on a side, straight (not premultiplied) RGBA.
    pub fn rgba(look: &IconLook, ink: Ink, side: u32) -> Result<Vec<u8>, IconError> {
        AppIcon::render_rgba(&Self::svg(look, ink), side)
    }
}
