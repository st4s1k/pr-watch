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
`<state_dir>/ui.json`. The menu-bar icon follows the menu bar, never the theme.
