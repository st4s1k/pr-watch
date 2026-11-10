//! A field's red text shows as you type, checked in the page with the server's own rules (`fields::page()`), and says
//! what Save would say for the same value (`fields::broken`). Looks: `settingsframe.css`. Each runs in headless Chrome
//! against the real server; the page's htmx is off there, so the text can only come from the page's own check.
use crate::common;

use common::browser;
use common::server::Server;
use common::PRW;
use prw_settings::fields;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90,
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

/// What a person types in a field, and what the form sends for it (the same text, but for an interval, whose number
/// box sends its seconds).
type Typed = (&'static str, &'static str, &'static str);

/// Each text typed into its field, then the red text under it read in the same tick; it must be the one Save gives.
fn same_words(section: &str, typed: &[Typed]) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    let script = format!(
        r#"const cases = {};
  const out = [];
  for (const [name, text] of cases) {{
    const box = document.querySelector(`.timefield[data-key="${{name}}"] .tnum`) || document.querySelector(`[name="${{name}}"]`);
    if (!box) throw new Error('no field ' + name);
    box.value = text;
    box.dispatchEvent(new Event('input', {{bubbles: true}}));
    out.push(document.getElementById('e-' + name.replace(/\./g, '_')).textContent);
  }}
  return out;"#,
        json!(typed.iter().map(|(n, t, _)| [n, t]).collect::<Vec<_>>())
    );
    let got = browser::run(&server, &format!("/settings/{section}"), &script);
    server.stop();
    let Some(got) = got else { return };
    for ((name, text, sent), shown) in typed.iter().zip(got.as_array().unwrap()) {
        let said = fields::broken(fields::field(name).unwrap(), &json!(sent)).unwrap_or("");
        assert_eq!(shown, said, "{name} typed as {text:?}: {got}");
    }
}

#[test]
fn the_red_text_shows_at_the_keystroke_with_the_words_save_gives() {
    same_words(
        "checking",
        &[
            ("working_hours.from", "08:00", "08:00"),
            ("working_hours.from", "8:00", "8:00"),
            ("working_hours.from", "25:00", "25:00"),
            ("working_hours.from", "x", "x"),
            ("errors.still_failing_minutes", "-1", "-1"),
            ("errors.still_failing_minutes", "0", "0"),
            ("errors.still_failing_minutes", "2.5", "2.5"),
            // more than Save's whole number can hold
            (
                "errors.still_failing_minutes",
                "99999999999999999999",
                "99999999999999999999",
            ),
            ("errors.still_failing_minutes", "+5", "+5"),
            ("check_interval", "0.2", "12"),
            ("check_interval", "1", "60"),
        ],
    );
    same_words(
        "reviews",
        &[
            ("auto_review.at_once.prs", "0", "0"),
            ("auto_review.at_once.prs", "8", "8"),
            ("auto_review.at_once.prs", "9", "9"),
        ],
    );
    same_words("github", &[("me", "", ""), ("me", "someone", "someone")]);
}
