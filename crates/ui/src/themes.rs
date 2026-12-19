use crate::theme::{hex, Marks, Palette, Roles, SPRING_NIGHT};

pub const SPRING: Palette = Palette::on_light(
    Roles {
        chrome: hex(0xe3ecdd),
        side: hex(0xedf4e9),
        bg: hex(0xf7faf4),
        panel: hex(0xffffff),
        raised: hex(0xf2f7ee),
        line: hex(0xd3dfcc),
        selected: hex(0xe2f3d8),
        text: hex(0x191e1e),
        muted: hex(0x505e5b),
        faint: hex(0x5a6865),
        blue: hex(0x0766b8),
        amber: hex(0x975801),
        green: hex(0x2b7612),
        red: hex(0xb42318),
        violet: hex(0x733fcd),
        teal: hex(0x07727e),
        orange: hex(0xad3d0d),
    },
    Marks {
        blue: hex(0x398adf),
        amber: hex(0xc07724),
        green: hex(0x4d9739),
        red: hex(0xe75746),
        violet: hex(0x9a6bfc),
        teal: hex(0x0096a6),
        orange: hex(0xd9653c),
    },
);

pub const LIGHT: Palette = Palette::on_light(
    Roles {
        chrome: hex(0xe5e8ed),
        side: hex(0xeff1f5),
        bg: hex(0xf8f9fb),
        panel: hex(0xffffff),
        raised: hex(0xf3f5f8),
        line: hex(0xd5dae1),
        selected: hex(0xe3ebff),
        text: hex(0x16181d),
        muted: hex(0x59606c),
        faint: hex(0x5e6572),
        blue: hex(0x1d4ed8),
        amber: hex(0x9a5700),
        green: hex(0x007835),
        red: hex(0xc2261d),
        violet: hex(0x6f3fcf),
        teal: hex(0x05708c),
        orange: hex(0xb93a00),
    },
    Marks {
        blue: hex(0x487dff),
        amber: hex(0xbf7424),
        green: hex(0x359753),
        red: hex(0xea5041),
        violet: hex(0x946afd),
        teal: hex(0x0890b3),
        orange: hex(0xdf5c30),
    },
);

pub const DARCULA: Palette = Palette::from_roles(Roles {
    chrome: hex(0x323537),
    side: hex(0x303335),
    bg: hex(0x2b2b2b),
    panel: hex(0x343739),
    raised: hex(0x3c3f41),
    line: hex(0x4e5254),
    selected: hex(0x233b52),
    text: hex(0xd8d8d8),
    muted: hex(0xc0c4c9),
    faint: hex(0xb4b8bd),
    blue: hex(0x88beff),
    amber: hex(0xf0be60),
    green: hex(0x77cf84),
    red: hex(0xff9c9c),
    violet: hex(0xd2b3e6),
    teal: hex(0x7ccbed),
    orange: hex(0xf5a662),
});

pub const GRUVBOX_DARK: Palette = Palette::from_roles(Roles {
    chrome: hex(0x1d2021),
    side: hex(0x282828),
    bg: hex(0x32302f),
    panel: hex(0x393533),
    raised: hex(0x423d3a),
    line: hex(0x544d48),
    selected: hex(0x2f3e38),
    text: hex(0xebdbb2),
    muted: hex(0xd2c3aa),
    faint: hex(0xc5b79f),
    blue: hex(0xa3ccbd),
    amber: hex(0xfabd2f),
    green: hex(0xc2c638),
    red: hex(0xff9b8d),
    violet: hex(0xe6a5b6),
    teal: hex(0x9cd08b),
    orange: hex(0xff9c45),
});

pub const GRUVBOX_LIGHT: Palette = Palette::on_light(
    Roles {
        chrome: hex(0xebdbb2),
        side: hex(0xf2e5bc),
        bg: hex(0xfbf1c7),
        panel: hex(0xfef8dd),
        raised: hex(0xf6eac1),
        line: hex(0xd5c4a1),
        selected: hex(0xe3e6bd),
        text: hex(0x3c3836),
        muted: hex(0x504945),
        faint: hex(0x635951),
        blue: hex(0x076678),
        amber: hex(0x885600),
        green: hex(0x676200),
        red: hex(0x9d0006),
        violet: hex(0x8b3c6e),
        teal: hex(0x346d4b),
        orange: hex(0xaf3a03),
    },
    Marks {
        blue: hex(0x058ca5),
        amber: hex(0xb1720c),
        green: hex(0x888204),
        red: hex(0xdc4f43),
        violet: hex(0xb96197),
        teal: hex(0x239158),
        orange: hex(0xd35b30),
    },
);

pub const GITHUB_LIGHT: Palette = Palette::on_light(
    Roles {
        chrome: hex(0xe4e9ee),
        side: hex(0xeff2f5),
        bg: hex(0xf6f8fa),
        panel: hex(0xffffff),
        raised: hex(0xf2f5f7),
        line: hex(0xd1d9e0),
        selected: hex(0xd5efff),
        text: hex(0x1f2328),
        muted: hex(0x59636e),
        faint: hex(0x5d656d),
        blue: hex(0x0062d0),
        amber: hex(0x8c5e01),
        green: hex(0x09772f),
        red: hex(0xc81728),
        violet: hex(0x733fcd),
        teal: hex(0x047178),
        orange: hex(0xaf4600),
    },
    Marks {
        blue: hex(0x2f84f7),
        amber: hex(0xb47905),
        green: hex(0x39984e),
        red: hex(0xf1484a),
        violet: hex(0x9869f9),
        teal: hex(0x0b949d),
        orange: hex(0xd66429),
    },
);

pub const GITHUB_DARK: Palette = Palette::from_roles(Roles {
    chrome: hex(0x010409),
    side: hex(0x161b22),
    bg: hex(0x0d1117),
    panel: hex(0x161b22),
    raised: hex(0x21262d),
    line: hex(0x30363d),
    selected: hex(0x172b45),
    text: hex(0xe6edf3),
    muted: hex(0xa3acb7),
    faint: hex(0x97a0ab),
    blue: hex(0x72b6ff),
    amber: hex(0xe0a832),
    green: hex(0x4ec960),
    red: hex(0xff847c),
    violet: hex(0xbc94ff),
    teal: hex(0x4bd0da),
    orange: hex(0xee8a4a),
});

pub const LATTE: Palette = Palette::on_light(
    Roles {
        chrome: hex(0xdce0e8),
        side: hex(0xe6e9ef),
        bg: hex(0xeff1f5),
        panel: hex(0xfafbfd),
        raised: hex(0xeaedf2),
        line: hex(0xccd0da),
        selected: hex(0xdbe6fd),
        text: hex(0x3c3f57),
        muted: hex(0x585b72),
        faint: hex(0x5b5e71),
        blue: hex(0x0c56e4),
        amber: hex(0x8e5600),
        green: hex(0x1b7200),
        red: hex(0xc30232),
        violet: hex(0x781fdb),
        teal: hex(0x026d72),
        orange: hex(0xab3f00),
    },
    Marks {
        blue: hex(0x397bff),
        amber: hex(0xb87206),
        green: hex(0x34951c),
        red: hex(0xef3a50),
        violet: hex(0x9b5efe),
        teal: hex(0x119097),
        orange: hex(0xdf5606),
    },
);

pub const FRAPPE: Palette = Palette::from_roles(Roles {
    chrome: hex(0x232634),
    side: hex(0x292c3c),
    bg: hex(0x303446),
    panel: hex(0x383c4f),
    raised: hex(0x40455a),
    line: hex(0x525870),
    selected: hex(0x2d3b57),
    text: hex(0xd5defe),
    muted: hex(0xc8d1ef),
    faint: hex(0xbdc6e3),
    blue: hex(0xadc5ff),
    amber: hex(0xecd2a0),
    green: hex(0xb2dc97),
    red: hex(0xffacae),
    violet: hex(0xdab6f4),
    teal: hex(0x91d6cc),
    orange: hex(0xf6b18c),
});

pub const MACCHIATO: Palette = Palette::from_roles(Roles {
    chrome: hex(0x181926),
    side: hex(0x1e2030),
    bg: hex(0x24273a),
    panel: hex(0x303448),
    raised: hex(0x3a3e54),
    line: hex(0x4c516a),
    selected: hex(0x283754),
    text: hex(0xd5defd),
    muted: hex(0xc5ceef),
    faint: hex(0xb8c0dc),
    blue: hex(0xa3c0ff),
    amber: hex(0xf0d8a5),
    green: hex(0xade09c),
    red: hex(0xffa4b1),
    violet: hex(0xd1b1fa),
    teal: hex(0x92dcd1),
    orange: hex(0xf7b28c),
});

pub const MOCHA: Palette = Palette::from_roles(Roles {
    chrome: hex(0x11111b),
    side: hex(0x181825),
    bg: hex(0x1e1e2e),
    panel: hex(0x2a2b3c),
    raised: hex(0x36384b),
    line: hex(0x494c61),
    selected: hex(0x243350),
    text: hex(0xcdd6f4),
    muted: hex(0xbec6e2),
    faint: hex(0xb0b6d0),
    blue: hex(0x96beff),
    amber: hex(0xf9e2af),
    green: hex(0xa6e3a1),
    red: hex(0xf698b3),
    violet: hex(0xcfaef9),
    teal: hex(0x94e2d5),
    orange: hex(0xfab387),
});

pub const OCEAN_BREEZE_DARK: Palette = Palette::from_roles(Roles {
    chrome: hex(0x151b20),
    side: hex(0x1a1f24),
    bg: hex(0x0f1419),
    panel: hex(0x1a2026),
    raised: hex(0x252f3d),
    line: hex(0x323f50),
    selected: hex(0x163348),
    text: hex(0xe0e6ed),
    muted: hex(0xb4c2c9),
    faint: hex(0x9eb0bd),
    blue: hex(0x5cc9f5),
    amber: hex(0xffb84d),
    green: hex(0x44cc68),
    red: hex(0xff8282),
    violet: hex(0xdda0dd),
    teal: hex(0x40e0d0),
    orange: hex(0xffa07a),
});

pub const OCEAN_BREEZE_LIGHT: Palette = Palette::on_light(
    Roles {
        chrome: hex(0x0074b8),
        side: hex(0xe8f3fa),
        bg: hex(0xf4f9fd),
        panel: hex(0xffffff),
        raised: hex(0xedf6fb),
        line: hex(0xcfe1ee),
        selected: hex(0xd9f0fb),
        text: hex(0x0b2540),
        muted: hex(0x4a6379),
        faint: hex(0x54697d),
        blue: hex(0x0369a1),
        amber: hex(0x9a5700),
        green: hex(0x057555),
        red: hex(0xb42318),
        violet: hex(0x6f3fcf),
        teal: hex(0x06726b),
        orange: hex(0xad3d0d),
    },
    Marks {
        blue: hex(0x2c8ccc),
        amber: hex(0xc07526),
        green: hex(0x00996f),
        red: hex(0xe65545),
        violet: hex(0x946afd),
        teal: hex(0x02968c),
        orange: hex(0xd8643b),
    },
);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
    System,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Dark, Mode::Light, Mode::System];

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

    pub fn is_dark(self, system: Option<egui::Theme>) -> bool {
        match self {
            Mode::Dark => true,
            Mode::Light => false,
            Mode::System => system != Some(egui::Theme::Light),
        }
    }
}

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
            "our own",
            &OCEAN_BREEZE_LIGHT,
        ),
    ];

    pub fn of_side(dark: bool) -> impl Iterator<Item = &'static Scheme> {
        Self::ALL.iter().filter(move |scheme| scheme.dark == dark)
    }

    pub fn default_for(dark: bool) -> &'static Scheme {
        Self::of_side(dark).next().unwrap_or(&Self::ALL[0])
    }

    pub fn pick(id: &str, dark: bool) -> &'static Scheme {
        Self::of_side(dark)
            .find(|scheme| scheme.id == id)
            .unwrap_or_else(|| Self::default_for(dark))
    }
}
