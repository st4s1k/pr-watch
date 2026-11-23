// The themes of the window, one palette each, and the list they are picked from. A palette of the list is made from a
// handful of colours (`Roles`, in `theme.rs`): the grounds, the text, and the six state colours. The washes, edges and fills between them
// are mixes of those, so a theme is as long as its source's own colours and no more. Spring Night, the first theme, is
// written out in `theme.rs` as it was drawn. Each colour here is copied from the source named beside the palette (a
// permissive licence), except the two themes that are our own, Spring and Light, which are tuned to the contrast checks of
// `crates/ui/tests/themes.rs`. This file is where raw colours may stand, as `theme.rs` is.
use crate::theme::{hex, Palette, Roles, SPRING_NIGHT};

/// Spring light: the light twin of Spring Night, with the same green accent. Our own.
pub const SPRING: Palette = Palette::from_roles(Roles {
    chrome: hex(0xe6ece0),
    side: hex(0xeef3e9),
    bg: hex(0xf8faf5),
    panel: hex(0xffffff),
    raised: hex(0xe6ede0),
    line: hex(0xd0dac8),
    selected: hex(0xd9ebcf),
    text: hex(0x1b2418),
    muted: hex(0x435240),
    faint: hex(0x5d6b59),
    blue: hex(0x1f68a8),
    amber: hex(0x8a5a00),
    green: hex(0x2f7d1a),
    red: hex(0xb3261e),
    violet: hex(0x6a4bb8),
    teal: hex(0x0d7480),
    orange: hex(0xb04e1a),
});

/// Light: our own light, a plain grey one with no colour of its own.
pub const LIGHT: Palette = Palette::from_roles(Roles {
    chrome: hex(0xe8eaee),
    side: hex(0xf0f2f5),
    bg: hex(0xfafbfc),
    panel: hex(0xffffff),
    raised: hex(0xeceff3),
    line: hex(0xd3d8df),
    selected: hex(0xdde4f6),
    text: hex(0x1b1e25),
    muted: hex(0x474e5d),
    faint: hex(0x626a79),
    blue: hex(0x3a52c8),
    amber: hex(0x8a5a00),
    green: hex(0x1c7a43),
    red: hex(0xbe2a3b),
    violet: hex(0x6445c0),
    teal: hex(0x0c7685),
    orange: hex(0xb04f1d),
});

/// Darcula, from IntelliJ Community's `darcula.theme.json` and its editor scheme (Apache 2.0): the tool windows' #3C3F41
/// over the editor's #2B2B2B, the selection #345F85, the link blue, the group lines.
pub const DARCULA: Palette = Palette::from_roles(Roles {
    chrome: hex(0x3c3f41),
    side: hex(0x3c3f41),
    bg: hex(0x2b2b2b),
    panel: hex(0x3c3f41),
    raised: hex(0x4c5052),
    line: hex(0x515151),
    selected: hex(0x345f85),
    text: hex(0xbbbbbb),
    muted: hex(0x9a9da1),
    faint: hex(0x808080),
    blue: hex(0x589df6),
    amber: hex(0xd9a343),
    green: hex(0x499c54),
    red: hex(0xe74848),
    violet: hex(0x9876aa),
    teal: hex(0x5eacd0),
    orange: hex(0xcc7832),
});

/// Gruvbox dark, from morhetz/gruvbox (MIT): its bg0_h to bg3, fg1, fg3, fg4 and the bright accents.
pub const GRUVBOX_DARK: Palette = Palette::from_roles(Roles {
    chrome: hex(0x1d2021),
    side: hex(0x282828),
    bg: hex(0x32302f),
    panel: hex(0x3c3836),
    raised: hex(0x504945),
    line: hex(0x504945),
    selected: hex(0x504945),
    text: hex(0xebdbb2),
    muted: hex(0xbdae93),
    faint: hex(0xa89984),
    blue: hex(0x83a598),
    amber: hex(0xfabd2f),
    green: hex(0xb8bb26),
    red: hex(0xfb4934),
    violet: hex(0xd3869b),
    teal: hex(0x8ec07c),
    orange: hex(0xfe8019),
});

/// Gruvbox light, from morhetz/gruvbox (MIT): its bg0 to bg2, fg1, fg3, fg4 and the faded accents.
pub const GRUVBOX_LIGHT: Palette = Palette::from_roles(Roles {
    chrome: hex(0xebdbb2),
    side: hex(0xf2e5bc),
    bg: hex(0xfbf1c7),
    panel: hex(0xf9f5d7),
    raised: hex(0xebdbb2),
    line: hex(0xd5c4a1),
    selected: hex(0xd5c4a1),
    text: hex(0x3c3836),
    muted: hex(0x504945),
    faint: hex(0x665c54),
    blue: hex(0x076678),
    amber: hex(0xb57614),
    green: hex(0x79740e),
    red: hex(0x9d0006),
    violet: hex(0x8f3f71),
    teal: hex(0x427b58),
    orange: hex(0xaf3a03),
});

/// GitHub light, from primer/github-vscode-theme (MIT): canvas, subtle canvas, border, fg and the accents of Primer.
pub const GITHUB_LIGHT: Palette = Palette::from_roles(Roles {
    chrome: hex(0xeaeef2),
    side: hex(0xf6f8fa),
    bg: hex(0xffffff),
    panel: hex(0xffffff),
    raised: hex(0xf3f4f6),
    line: hex(0xd0d7de),
    selected: hex(0xddf4ff),
    text: hex(0x1f2328),
    muted: hex(0x57606a),
    faint: hex(0x6e7781),
    blue: hex(0x0969da),
    amber: hex(0x9a6700),
    green: hex(0x1a7f37),
    red: hex(0xcf222e),
    violet: hex(0x8250df),
    teal: hex(0x1b7c83),
    orange: hex(0xbc4c00),
});

/// GitHub dark, from primer/github-vscode-theme (MIT): canvas, subtle canvas, border, fg and the accents of Primer.
pub const GITHUB_DARK: Palette = Palette::from_roles(Roles {
    chrome: hex(0x010409),
    side: hex(0x161b22),
    bg: hex(0x0d1117),
    panel: hex(0x161b22),
    raised: hex(0x21262d),
    line: hex(0x30363d),
    selected: hex(0x132339),
    text: hex(0xe6edf3),
    muted: hex(0x7d8590),
    faint: hex(0x6e7681),
    blue: hex(0x58a6ff),
    amber: hex(0xd29922),
    green: hex(0x3fb950),
    red: hex(0xf85149),
    violet: hex(0xa371f7),
    teal: hex(0x39c5cf),
    orange: hex(0xdb6d28),
});

/// Catppuccin Latte, from catppuccin/palette (MIT): crust, mantle and base for the grounds, surface0 and surface1, text,
/// subtext1 and overlay2, and the flavour's own accents.
pub const LATTE: Palette = Palette::from_roles(Roles {
    chrome: hex(0xdce0e8),
    side: hex(0xe6e9ef),
    bg: hex(0xeff1f5),
    panel: hex(0xccd0da),
    raised: hex(0xbcc0cc),
    line: hex(0xbcc0cc),
    selected: hex(0xbcc0cc),
    text: hex(0x4c4f69),
    muted: hex(0x5c5f77),
    faint: hex(0x7c7f93),
    blue: hex(0x1e66f5),
    amber: hex(0xdf8e1d),
    green: hex(0x40a02b),
    red: hex(0xd20f39),
    violet: hex(0x8839ef),
    teal: hex(0x179299),
    orange: hex(0xfe640b),
});

/// Catppuccin Frappé, from catppuccin/palette (MIT).
pub const FRAPPE: Palette = Palette::from_roles(Roles {
    chrome: hex(0x232634),
    side: hex(0x292c3c),
    bg: hex(0x303446),
    panel: hex(0x414559),
    raised: hex(0x51576d),
    line: hex(0x51576d),
    selected: hex(0x51576d),
    text: hex(0xc6d0f5),
    muted: hex(0xb5bfe2),
    faint: hex(0x949cbb),
    blue: hex(0x8caaee),
    amber: hex(0xe5c890),
    green: hex(0xa6d189),
    red: hex(0xe78284),
    violet: hex(0xca9ee6),
    teal: hex(0x81c8be),
    orange: hex(0xef9f76),
});

/// Catppuccin Macchiato, from catppuccin/palette (MIT).
pub const MACCHIATO: Palette = Palette::from_roles(Roles {
    chrome: hex(0x181926),
    side: hex(0x1e2030),
    bg: hex(0x24273a),
    panel: hex(0x363a4f),
    raised: hex(0x494d64),
    line: hex(0x494d64),
    selected: hex(0x494d64),
    text: hex(0xcad3f5),
    muted: hex(0xb8c0e0),
    faint: hex(0x939ab7),
    blue: hex(0x8aadf4),
    amber: hex(0xeed49f),
    green: hex(0xa6da95),
    red: hex(0xed8796),
    violet: hex(0xc6a0f6),
    teal: hex(0x8bd5ca),
    orange: hex(0xf5a97f),
});

/// Catppuccin Mocha, from catppuccin/palette (MIT).
pub const MOCHA: Palette = Palette::from_roles(Roles {
    chrome: hex(0x11111b),
    side: hex(0x181825),
    bg: hex(0x1e1e2e),
    panel: hex(0x313244),
    raised: hex(0x45475a),
    line: hex(0x45475a),
    selected: hex(0x45475a),
    text: hex(0xcdd6f4),
    muted: hex(0xbac2de),
    faint: hex(0x9399b2),
    blue: hex(0x89b4fa),
    amber: hex(0xf9e2af),
    green: hex(0xa6e3a1),
    red: hex(0xf38ba8),
    violet: hex(0xcba6f7),
    teal: hex(0x94e2d5),
    orange: hex(0xfab387),
});

/// Ocean Breeze Dark, from creativwork/ocean-breeze-dark-theme (MIT): its editor, side bar and input grounds, its text,
/// teal, sky blue, salmon and plum.
pub const OCEAN_BREEZE_DARK: Palette = Palette::from_roles(Roles {
    chrome: hex(0x1a1f23),
    side: hex(0x1a1f23),
    bg: hex(0x0f1419),
    panel: hex(0x1a1f23),
    raised: hex(0x2d3748),
    line: hex(0x2d3748),
    selected: hex(0x2d3748),
    text: hex(0xe0e6ed),
    muted: hex(0xb0bec5),
    faint: hex(0x8a9ba8),
    blue: hex(0x5cc9f5),
    amber: hex(0xffb84d),
    green: hex(0x40c463),
    red: hex(0xff6b6b),
    violet: hex(0xdda0dd),
    teal: hex(0x40e0d0),
    orange: hex(0xffa07a),
});

/// Ocean Breeze Light, from creativwork/ocean-breeze-light-theme (MIT): its white editor over the warm side bar, its
/// text, teal, blue, salmon and violet.
pub const OCEAN_BREEZE_LIGHT: Palette = Palette::from_roles(Roles {
    chrome: hex(0xececec),
    side: hex(0xf9f7f3),
    bg: hex(0xffffff),
    panel: hex(0xf3f3f3),
    raised: hex(0xececec),
    line: hex(0xdcdce2),
    selected: hex(0xe4e6f1),
    text: hex(0x170f11),
    muted: hex(0x616161),
    faint: hex(0x6b6769),
    blue: hex(0x0197f6),
    amber: hex(0xe9a700),
    green: hex(0x00bc00),
    red: hex(0xca4b51),
    violet: hex(0xca7bf7),
    teal: hex(0x0fa3b1),
    orange: hex(0xf7a072),
});

/// Whether the window is dark, light or follows the system.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
    System,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Dark, Mode::Light, Mode::System];

    /// The word `prw` keeps for it.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Dark => "dark",
            Mode::Light => "light",
            Mode::System => "system",
        }
    }

    pub fn from_word(word: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|mode| mode.word() == word)
    }

    pub fn label(self) -> &'static str {
        match self {
            Mode::Dark => "Dark",
            Mode::Light => "Light",
            Mode::System => "System",
        }
    }

    /// Whether the dark pick is the one shown, given the look the system is in. System with no look given is dark, as the
    /// window was before it had themes.
    pub fn is_dark(self, system: Option<egui::Theme>) -> bool {
        match self {
            Mode::Dark => true,
            Mode::Light => false,
            Mode::System => system != Some(egui::Theme::Light),
        }
    }
}

/// One theme of the list: what `prw` keeps it as, what it is called, where its colours come from and its palette.
#[derive(Clone, Copy, Debug)]
pub struct Scheme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub source: &'static str,
    pub palette: &'static Palette,
}

const fn scheme(
    id: &'static str,
    name: &'static str,
    dark: bool,
    source: &'static str,
    palette: &'static Palette,
) -> Scheme {
    Scheme {
        id,
        name,
        dark,
        source,
        palette,
    }
}

impl Scheme {
    /// Every theme, the dark ones and then the light ones, each side in the order the pickers list it.
    pub const ALL: &'static [Scheme] = &[
        scheme(
            "springnight",
            "Spring Night",
            true,
            "our own",
            &SPRING_NIGHT,
        ),
        scheme(
            "darcula",
            "Darcula",
            true,
            "IntelliJ Community, darcula.theme.json (Apache 2.0)",
            &DARCULA,
        ),
        scheme(
            "gruvboxdark",
            "Gruvbox Dark",
            true,
            "morhetz/gruvbox (MIT)",
            &GRUVBOX_DARK,
        ),
        scheme(
            "githubdark",
            "GitHub Dark",
            true,
            "primer/github-vscode-theme (MIT)",
            &GITHUB_DARK,
        ),
        scheme(
            "frappe",
            "Catppuccin Frappé",
            true,
            "catppuccin/palette (MIT)",
            &FRAPPE,
        ),
        scheme(
            "macchiato",
            "Catppuccin Macchiato",
            true,
            "catppuccin/palette (MIT)",
            &MACCHIATO,
        ),
        scheme(
            "mocha",
            "Catppuccin Mocha",
            true,
            "catppuccin/palette (MIT)",
            &MOCHA,
        ),
        scheme(
            "oceanbreezedark",
            "Ocean Breeze Dark",
            true,
            "creativwork/ocean-breeze-dark-theme (MIT)",
            &OCEAN_BREEZE_DARK,
        ),
        scheme("spring", "Spring", false, "our own", &SPRING),
        scheme("light", "Light", false, "our own", &LIGHT),
        scheme(
            "gruvboxlight",
            "Gruvbox Light",
            false,
            "morhetz/gruvbox (MIT)",
            &GRUVBOX_LIGHT,
        ),
        scheme(
            "githublight",
            "GitHub Light",
            false,
            "primer/github-vscode-theme (MIT)",
            &GITHUB_LIGHT,
        ),
        scheme(
            "latte",
            "Catppuccin Latte",
            false,
            "catppuccin/palette (MIT)",
            &LATTE,
        ),
        scheme(
            "oceanbreezelight",
            "Ocean Breeze Light",
            false,
            "creativwork/ocean-breeze-light-theme (MIT)",
            &OCEAN_BREEZE_LIGHT,
        ),
    ];

    /// The themes of one side, in the order the pickers list them.
    pub fn of_side(dark: bool) -> impl Iterator<Item = &'static Scheme> {
        Self::ALL.iter().filter(move |scheme| scheme.dark == dark)
    }

    /// The first theme of a side: Spring Night for dark, Spring for light.
    pub fn default_for(dark: bool) -> &'static Scheme {
        Self::of_side(dark).next().expect("each side has a theme")
    }

    /// The theme of `id` on a side, or the side's first when `id` is not one of its themes.
    pub fn pick(id: &str, dark: bool) -> &'static Scheme {
        Self::of_side(dark)
            .find(|scheme| scheme.id == id)
            .unwrap_or_else(|| Self::default_for(dark))
    }
}
