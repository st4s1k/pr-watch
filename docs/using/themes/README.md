# Themes

The dashboard's colours. Pick one that is easy on your eyes. Back to [Using the dashboard](../README.md) · the
[README](../../../README.md).

![The dashboard in each theme: Light, GitHub Light, Ocean Breeze, Spring, Spring Night, Steampunk, GitHub Dark, Dark and Cosmic](themes.png)

The themes come in families. A family has a Light and a Dark, or only one of them. A family with both also has
**Auto**: its Light by day and its Dark by night, as macOS switches.

- **Plain**: **Light**, **Dark** and **Auto**. Plain · Auto is the default.
- **GitHub**: **GitHub Light**, **GitHub Dark** and **Auto**, in GitHub's own colours.
- **Spring**: **Spring** (light), **Spring Night** (dark) and **Auto**, in the Spring green.
- **Ocean Breeze**: light only, light blue.
- **Cosmic**: dark only, calm night blue with faint stars.
- **Steampunk**: dark only, in metals.

The light themes draw a thin edge round each surface, so the parts stand apart on the white page.

Pick one with the theme button next to ⚙ Settings: one row per family, with its **Light**, **Dark** and **Auto** on
the row. Or in ⚙ Settings → General → **Theme**: pick the family's tile, then its **Mode** under the tiles. A mode the
family lacks is greyed, and the words beside it say why, such as "Cosmic is dark only".

pr-watch keeps your choice, so the app, the menu-bar panel, a browser tab and the phone show the same theme, also
after a restart; a choice made in one shows in the others at their next refresh. It is not in `config.json`, but in
`pr-watch.db`. The menu-bar icon follows the menu bar, never the theme.

## In the new window

The new window has its own list, in ⚙ Settings → **Appearance**. **Mode** is Dark, Light or System, and System follows the
look of your system. **Dark theme** and **Light theme** each pick a palette for their side, and the window recolours at
once.

- Dark: Spring Night, Darcula, Gruvbox Dark, GitHub Dark, Catppuccin Frappé, Macchiato and Mocha, Ocean Breeze Dark.
- Light: Spring, Light, Gruvbox Light, GitHub Light, Catppuccin Latte, Ocean Breeze Light.

Each theme names where its colours come from beside its picker. They are our own (Spring Night, Spring, Light), IntelliJ
Community (Darcula, Apache 2.0), morhetz/gruvbox, primer/github-vscode-theme, catppuccin/palette and creativwork's Ocean
Breeze themes (all MIT). A pick is a look, not a setting: pr-watch keeps it at once in `<state_dir>/ui.json` as `mode`,
`darkTheme` and `lightTheme`, and there is no Save and no Undo.
