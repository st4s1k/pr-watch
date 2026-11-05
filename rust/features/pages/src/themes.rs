//! The themes of the page and their families (the old `theme.js`), for Settings' Theme: one tile for each family with
//! its swatch, and under them Mode, Light, Dark and Auto, the ones a family lacks greyed with why. The page's script
//! (`static/look.js`) reads each tile's `data-modes`, so a pick applies at once and is kept with the app.
use serde_json::{json, Map, Value};

/// (id, name, hint): the pickers' order.
const FAMILIES: [(&str, &str, &str); 6] = [
    ("plain", "Plain", "no colour of its own"),
    ("github", "GitHub", "GitHub's own colours"),
    ("spring", "Spring", "Spring Boot green"),
    ("ocean", "Ocean Breeze", "light blue"),
    ("cosmic", "Cosmic", "calm night blue"),
    ("steampunk", "Steampunk", "metals on gunmetal"),
];
const MODES: [(&str, &str); 3] = [("light", "Light"), ("dark", "Dark"), ("auto", "Auto")];
/// (id, name, family, mode): every theme the page keeps (old ids stay).
const THEMES: [(&str, &str, &str, &str); 12] = [
    ("light", "Light", "plain", "light"),
    ("dark", "Dark", "plain", "dark"),
    ("auto", "Auto", "plain", "auto"),
    ("githublight", "GitHub Light", "github", "light"),
    ("githubdark", "GitHub Dark", "github", "dark"),
    ("githubauto", "GitHub Auto", "github", "auto"),
    ("spring", "Spring", "spring", "light"),
    ("springnight", "Spring Night", "spring", "dark"),
    ("springauto", "Spring Auto", "spring", "auto"),
    ("ocean", "Ocean Breeze", "ocean", "light"),
    ("cosmic", "Cosmic", "cosmic", "dark"),
    ("steampunk", "Steampunk", "steampunk", "dark"),
];

fn name(id: &str) -> &'static str {
    THEMES.iter().find(|t| t.0 == id).map_or("Auto", |t| t.1)
}

fn in_family(family: &str, mode: &str) -> Option<&'static str> {
    THEMES
        .iter()
        .find(|t| t.2 == family && t.3 == mode)
        .map(|t| t.0)
}

/// A theme in words: its name; an Auto what it shows.
fn how(id: &str) -> String {
    let theme = THEMES.iter().find(|t| t.0 == id);
    match theme {
        Some((_, _, family, "auto")) => format!(
            "Auto: {} by day, {} by night, as macOS",
            name(in_family(family, "light").unwrap_or(id)),
            name(in_family(family, "dark").unwrap_or(id))
        ),
        _ => name(id).to_string(),
    }
}

/// The tiles and the Mode control for the theme in force (an unknown or empty one is Auto, as the page treats it).
pub fn view(current: &str) -> Value {
    let theme = THEMES.iter().find(|t| t.0 == current).unwrap_or(&THEMES[2]);
    let (current, family, mode) = (theme.0, theme.2, theme.3);
    let only = |family: &str, name: &str| {
        let modes: Vec<&str> = MODES
            .iter()
            .filter(|(m, _)| in_family(family, m).is_some())
            .map(|(_, n)| *n)
            .collect();
        if modes.len() == 1 {
            format!("{name} is {} only", modes[0].to_lowercase())
        } else {
            String::new()
        }
    };
    let families: Vec<Value> = FAMILIES
        .iter()
        .map(|(id, label, hint)| {
            let mut modes = Map::new();
            for (mode, _) in MODES {
                if let Some(theme) = in_family(id, mode) {
                    modes.insert(mode.into(), json!({"id": theme, "how": how(theme)}));
                }
            }
            let swatches: Vec<&str> = ["light", "dark"]
                .iter()
                .filter_map(|m| in_family(id, m))
                .collect();
            json!({"id": id, "name": label, "hint": hint, "on": *id == family, "swatches": swatches,
                "modes": Value::Object(modes).to_string(), "only": only(id, label)})
        })
        .collect();
    let label = FAMILIES.iter().find(|f| f.0 == family).map_or("", |f| f.1);
    let modes: Vec<Value> = MODES
        .iter()
        .map(|(m, shown)| {
            let id = in_family(family, m);
            json!({"mode": m, "name": shown, "on": id == Some(current), "off": id.is_none(),
                "title": id.map_or_else(|| only(family, label), how)})
        })
        .collect();
    let note = if !only(family, label).is_empty() {
        only(family, label)
    } else if mode == "auto" {
        how(current)
    } else {
        String::new()
    };
    json!({"current": current, "families": families, "modes": modes, "note": note})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_of_one_mode_says_so_and_an_auto_says_what_it_shows() {
        let cosmic = view("cosmic");
        assert_eq!(cosmic["note"], "Cosmic is dark only");
        assert_eq!(cosmic["modes"][0]["off"], true);
        let spring = view("springauto");
        assert_eq!(
            spring["note"],
            "Auto: Spring by day, Spring Night by night, as macOS"
        );
        assert_eq!(spring["families"][2]["on"], true);
        assert_eq!(view("nonsense")["current"], "auto");
    }
}
