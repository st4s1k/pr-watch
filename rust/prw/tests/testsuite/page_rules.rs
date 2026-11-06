//! The page's own rules, checked on its files while the page stays (they were the old `test_architecture.py`'s):
//! components reach the server only through `ui/api.js`, take colours from the tokens, draw no shadow DOM, no system
//! select and no second help circle, and write htm's `${…}`, never JSX's `{…}`. Read straight from `dashboard/`.
use std::fs;
use std::path::{Path, PathBuf};

fn dashboard() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard")
}

/// (path under dashboard/, text) of each file under `folder` with the extension, the vendored libraries left out.
fn files(folder: &Path, ext: &str, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("a dashboard folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name != "vendor") {
                files(&path, ext, found);
            }
        } else if path.extension().is_some_and(|e| e == ext) {
            let name = path
                .strip_prefix(dashboard())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            found.push((name, fs::read_to_string(&path).unwrap()));
        }
    }
}

fn ui(ext: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    files(&dashboard().join("ui"), ext, &mut found);
    assert!(found.len() > 50, "the page's {ext} files were read");
    found
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Where `needle` starts in `text` with a character before it that `before` accepts (none counts as accepted).
fn found(text: &str, needle: &str, before: impl Fn(char) -> bool) -> bool {
    text.match_indices(needle)
        .any(|(at, _)| text[..at].chars().next_back().is_none_or(&before))
}

#[test]
fn components_reach_the_server_only_through_the_api_module() {
    for (name, code) in ui("js") {
        if name == "ui/api.js" {
            continue;
        }
        let bad = found(&code, "fetch(", |c| !is_word(c))
            || found(&code, "post(", |c| c != '.' && !is_word(c))
            || code.contains("XMLHttpRequest")
            || code.contains("EventSource");
        assert!(!bad, "{name} uses api.get / api.post (ui/api.js)");
    }
}

#[test]
fn components_use_colour_tokens_only() {
    for (name, css) in ui("css") {
        if name.ends_with("tokens.css") {
            continue;
        }
        let hex = css.match_indices('#').any(|(at, _)| {
            let digits = css[at + 1..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .count();
            (3..=8).contains(&digits)
                && css[at + 1 + digits..]
                    .chars()
                    .next()
                    .is_none_or(|c| !is_word(c))
        });
        let functions = ["rgb(", "rgba(", "hsl(", "hsla("]
            .iter()
            .any(|f| found(&css, f, |c| !is_word(c)));
        assert!(!hex && !functions, "{name}: use var(--…) from tokens.css");
    }
}

#[test]
fn the_page_draws_no_shadow_dom_no_system_list_and_one_help_circle() {
    for (name, code) in ui("js") {
        assert!(!code.contains("attachShadow"), "{name}: no shadow DOM");
        if name != "ui/switchhelp/switchhelp.js" {
            assert!(
                !code.contains("class=\"swhelp\""),
                "{name} draws switchHelp.Circle, not its own circle"
            );
        }
    }
    let mut every = ui("js");
    files(&dashboard(), "html", &mut every);
    for (name, code) in every {
        if name == "ui/didpanel/didpanel.js" {
            continue; // asked for: on a phone a native select
        }
        let system =
            code.contains("<select") || code.contains("<datalist") || code.contains(" list=\"");
        assert!(
            !system,
            "{name}: a choice opens ui/dropdown/'s list, never the system's"
        );
    }
}

#[test]
fn htm_templates_use_dollar_braces() {
    for (name, code) in ui("js") {
        for template in code.split("html`").skip(1) {
            let template = template.split('`').next().unwrap();
            assert!(
                !template.contains("={") && !template.contains(">{"),
                "{name}: htm takes ${{x}}, not JSX's {{x}}: {}",
                template.chars().take(60).collect::<String>()
            );
        }
    }
}

#[test]
fn a_planted_fetch_is_found_and_the_api_call_is_not() {
    assert!(found("x = fetch(url)", "fetch(", |c| !is_word(c)));
    assert!(!found("refetch(url)", "fetch(", |c| !is_word(c)));
    assert!(found("post(url)", "post(", |c| c != '.' && !is_word(c)));
    assert!(!found("api.post(url)", "post(", |c| c != '.' && !is_word(c)));
}
