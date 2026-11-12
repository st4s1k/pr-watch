//! The page's own rules, checked on its files while the page stays (they were the old `test_architecture.py`'s):
//! components reach the server only through `ui/api.js`, take colours from the tokens, draw no shadow DOM, no system
//! select and no second help circle, and write htm's `${…}`, never JSX's `{…}`. Read straight from `dashboard/`.
//! The look guards (DECISIONS, "Sizes, colours and spacing come only from shared tokens"): sizes, colours, corners,
//! tints, spacing, row states, buttons, folds and layers each have one home, read by `rawlooks.rs`. What older code
//! still writes raw is counted per file in `KEPT`, and a count only goes down.
use crate::common::server::Server;
use crate::common::PRW;
use crate::rawlooks;
use std::fs;
use std::path::{Path, PathBuf};
use testkit::Sandbox;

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

/// The Rust pages' own css, beside their templates.
const TEMPLATES: &str = "crates/features/pages/templates";

/// (path from the repo root, text) of the page's own css, html and js: `dashboard/` without the vendored libraries
/// and the tokens themselves, plus the css of the Rust pages' templates.
fn page_files() -> Vec<(String, String)> {
    let mut own = Vec::new();
    for ext in ["css", "html", "js"] {
        files(&dashboard(), ext, &mut own);
    }
    let mut found: Vec<(String, String)> = own
        .into_iter()
        .filter(|(name, _)| name != "ui/tokens.css")
        .map(|(name, text)| (format!("dashboard/{name}"), text))
        .collect();
    let templates = dashboard().join("..").join(TEMPLATES);
    for entry in fs::read_dir(templates).expect("the templates").flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "css") {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            found.push((
                format!("{TEMPLATES}/{name}"),
                fs::read_to_string(&path).unwrap(),
            ));
        }
    }
    found.sort();
    assert!(found.len() > 100, "the page's files were read");
    found
}

/// (path, css) of every style sheet of the page: each css file whole, and each html page's `<style>` bodies.
fn sheets() -> Vec<(String, String)> {
    page_files()
        .into_iter()
        .filter_map(|(name, text)| match name.rsplit('.').next() {
            Some("css") => Some((name, text)),
            Some("html") => Some((name, rawlooks::style_of(&text))),
            _ => None,
        })
        .collect()
}

/// What `guard` found against the kept rows, one line per file that drifted: a file with no row, a file with more
/// than its row, and a row that is now too high (so the table follows the code down). Each line ends with the row
/// to paste. `now` is (file, count, what was found, for the message) of every file read.
fn drift(
    guard: &str,
    hint: &str,
    now: &[(String, usize, String)],
    kept: &[(&str, &str, usize)],
) -> Vec<String> {
    let rows: Vec<(&str, usize)> = kept
        .iter()
        .filter(|row| row.0 == guard)
        .map(|row| (row.1, row.2))
        .collect();
    let mut lines = Vec::new();
    for (file, count, what) in now {
        let row = format!("(\"{guard}\", \"{file}\", {count}),");
        let before = rows.iter().find(|(name, _)| name == file).map(|row| row.1);
        match before {
            None if *count > 0 => lines.push(format!(
                "{file} writes its own {guard}{what}: {hint}. Its row: {row}"
            )),
            Some(b) if *count > b => lines.push(format!(
                "{file} writes more {guard} than before ({count}, kept {b}){what}: {hint}. Its row: {row}"
            )),
            Some(b) if *count == 0 => lines.push(format!(
                "{file} writes no {guard} of its own now (kept {b}): drop its row"
            )),
            Some(b) if *count < b => lines.push(format!(
                "{file} writes fewer {guard} than kept ({count}, kept {b}): lower the kept number. Its row: {row}"
            )),
            _ => {}
        }
    }
    for (file, b) in rows {
        if !now.iter().any(|(name, _, _)| name == file) {
            lines.push(format!(
                "{file} is not read for {guard} now (kept {b}): drop its row"
            ));
        }
    }
    lines
}

/// Fails with every file of `now` that drifted from the kept rows of `guard`.
fn refuse_drift(guard: &str, hint: &str, now: &[(String, usize, String)]) {
    let lines = drift(guard, hint, now, KEPT);
    assert!(lines.is_empty(), "\n{}", lines.join("\n"));
}

/// Fails with every drifted file of `guard`, when `count` is run on each of `texts`.
fn never_grows(
    guard: &str,
    hint: &str,
    texts: Vec<(String, String)>,
    count: impl Fn(&str) -> usize,
) {
    let now: Vec<(String, usize, String)> = texts
        .into_iter()
        .map(|(name, text)| (name, count(&text), String::new()))
        .collect();
    refuse_drift(guard, hint, &now);
}

/// The texts whose path does not hold `part`.
fn outside(texts: Vec<(String, String)>, part: &str) -> Vec<(String, String)> {
    texts
        .into_iter()
        .filter(|(name, _)| !name.contains(part))
        .collect()
}

#[test]
fn font_sizes_come_from_the_tokens() {
    for (name, text) in page_files() {
        let raw = rawlooks::sizes(&text);
        assert!(
            raw.is_empty(),
            "{name}: use var(--size-…) from ui/tokens.css: {raw:?}"
        );
    }
}

#[test]
fn text_colours_come_from_the_tokens() {
    for (name, text) in page_files() {
        let raw = rawlooks::text_colours(&text);
        assert!(
            raw.is_empty(),
            "{name}: use var(--…) from ui/tokens.css: {raw:?}"
        );
    }
}

#[test]
fn every_size_token_is_defined_once_and_used() {
    let tokens = fs::read_to_string(dashboard().join("ui/tokens.css")).unwrap();
    let page: String = page_files().into_iter().map(|(_, text)| text).collect();
    let faults = rawlooks::size_token_faults(&tokens, &page);
    assert!(faults.is_empty(), "ui/tokens.css: {faults:?}");
}

#[test]
fn colours_outside_ui_never_grow() {
    let hint = "add a token to ui/tokens.css (every theme) and use var(--…)";
    never_grows(
        "colours",
        hint,
        outside(sheets(), "dashboard/ui/"),
        rawlooks::colours,
    );
}

#[test]
fn corners_come_from_the_tokens() {
    let hint = "use var(--radius-l|m|s), or 50% / 999px for round";
    never_grows(
        "corners",
        hint,
        outside(page_files(), "/rowstate/"),
        rawlooks::corners,
    );
}

#[test]
fn tints_come_from_the_tokens() {
    never_grows(
        "tints",
        "use a --tint- token",
        outside(page_files(), "/rowstate/"),
        rawlooks::tints,
    );
}

#[test]
fn spacing_comes_from_the_tokens() {
    let now: Vec<(String, usize, String)> = sheets()
        .into_iter()
        .map(|(name, css)| {
            let raw = rawlooks::spaces(&css);
            (name, raw.len(), format!(": {}", raw.join("; ")))
        })
        .collect();
    refuse_drift("spacing", "use var(--space-…) from ui/tokens.css", &now);
}

/// A row no guard reads (a guard's name misspelt) or a second row for one file would keep nothing.
#[test]
fn every_kept_row_belongs_to_one_guard_and_one_file() {
    for (at, row) in KEPT.iter().enumerate() {
        assert!(GUARDS.contains(&row.0), "{row:?}: no guard has this name");
        let twice = KEPT[..at]
            .iter()
            .any(|other| (other.0, other.1) == (row.0, row.1));
        assert!(!twice, "{row:?}: a second row for this file");
    }
}

#[test]
fn row_states_live_in_rowstate() {
    for (name, css) in outside(sheets(), "/rowstate/") {
        let own = rawlooks::row_states(&css);
        assert!(
            own.is_empty(),
            "{name}: a row's hover, picked, lit or open look goes in ui/rowstate/: {own:?}"
        );
    }
}

#[test]
fn buttons_are_styled_only_in_ui_button() {
    let hint = "pick a variant and size from ui/button/, or add a variant there";
    never_grows("buttons", hint, outside(sheets(), "/ui/button/"), |css| {
        rawlooks::buttons(css).len()
    });
}

#[test]
fn only_a_fold_box_is_cut_or_masked() {
    let fold = fs::read_to_string(dashboard().join("ui/fold/fold.css")).unwrap();
    let cut = rawlooks::cuts(&fold);
    assert!(
        cut.is_empty(),
        "key the cut and fade on [data-fold].fold: {cut:?}"
    );
}

#[test]
fn component_style_sits_in_the_components_layer() {
    for (name, css) in ui("css") {
        if name.ends_with("tokens.css") {
            continue;
        }
        // The buttons sit in base, served before the pages' own CSS, so a page's button rule keeps winning until
        // the `buttons` rows of KEPT are gone.
        let layer = if name == "ui/button/button.css" {
            "base"
        } else {
            "components"
        };
        assert!(
            rawlooks::layered(&css, layer),
            "{name} is one @layer {layer} {{ … }} block"
        );
    }
}

/// A page's own button rule (a panel row's, a stepper's) wins over ui/button/ by coming after it.
#[test]
fn the_buttons_look_comes_before_the_pages_own_css() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"title": "PR Watch"}"#);
    let server = Server::start(&s, &[]);
    for path in ["/", "/gallery"] {
        let served = server.page(path).body;
        let button = served.find("button.primary {");
        let own = served.find("/* common.css */");
        assert!(
            button.is_some() && own.is_some(),
            "{path} serves the buttons and common.css"
        );
        assert!(
            button < own,
            "{path}: ui/button/ comes before the page's own CSS"
        );
    }
}

#[test]
fn a_planted_drift_is_named() {
    let kept = [
        ("corners", "a.css", 2),
        ("corners", "gone.css", 1),
        ("tints", "new.css", 9),
    ];
    let now = [
        ("new.css".to_string(), 1, ": n".to_string()),
        ("a.css".to_string(), 3, ": x; y; z".to_string()),
        ("clean.css".to_string(), 0, String::new()),
    ];
    let lines = drift("corners", "use a token", &now, &kept);
    assert_eq!(
        lines,
        [
            "new.css writes its own corners: n: use a token. Its row: (\"corners\", \"new.css\", 1),",
            "a.css writes more corners than before (3, kept 2): x; y; z: use a token. Its row: (\"corners\", \"a.css\", 3),",
            "gone.css is not read for corners now (kept 1): drop its row",
        ]
    );
    let fewer = [
        ("a.css".to_string(), 1, String::new()),
        ("gone.css".to_string(), 0, String::new()),
    ];
    assert_eq!(
        drift("corners", "use a token", &fewer, &kept),
        [
            "a.css writes fewer corners than kept (1, kept 2): lower the kept number. Its row: (\"corners\", \"a.css\", 1),",
            "gone.css writes no corners of its own now (kept 1): drop its row",
        ]
    );
    let same = [
        ("a.css".to_string(), 2, String::new()),
        ("gone.css".to_string(), 1, String::new()),
    ];
    assert!(drift("corners", "use a token", &same, &kept).is_empty());
}

/// The guards that keep rows in `KEPT`.
const GUARDS: [&str; 5] = ["colours", "corners", "tints", "spacing", "buttons"];

/// What older code still writes raw: (guard, file, count), measured on main on 2026-11-12. A count only goes down:
/// a file with more fails, and a file with fewer fails too and says "lower the kept number".
#[rustfmt::skip]
const KEPT: &[(&str, &str, usize)] = &[
    ("colours", "crates/features/pages/templates/pieces.css", 1),
    ("colours", "dashboard/index.html", 2),
    ("corners", "crates/features/pages/templates/pieces.css", 1),
    ("corners", "dashboard/ui/mineopen/mineopen.css", 4),
    ("corners", "dashboard/ui/prrow/prrow.css", 1),
    ("corners", "dashboard/ui/sidechat/sidechat.css", 1),
    ("corners", "dashboard/ui/sidegrip/sidegrip.css", 1),
    ("corners", "dashboard/ui/wordpick/wordpick.css", 1),
    ("tints", "crates/features/pages/templates/pages.css", 1),
    ("tints", "dashboard/common.css", 1),
    ("tints", "dashboard/index.html", 4),
    ("tints", "dashboard/ui/answerbox/answerbox.css", 2),
    ("tints", "dashboard/ui/answerround/answerround.css", 1),
    ("tints", "dashboard/ui/chat/chat.css", 2),
    ("tints", "dashboard/ui/checksteps/checksteps.css", 1),
    ("tints", "dashboard/ui/cidot/cidot.css", 2),
    ("tints", "dashboard/ui/criteria/criteria.css", 1),
    ("tints", "dashboard/ui/didpanel/didpanel.css", 3),
    ("tints", "dashboard/ui/draftfold/draftfold.css", 1),
    ("tints", "dashboard/ui/findings/findings.css", 2),
    ("tints", "dashboard/ui/minerow/minerow.css", 2),
    ("tints", "dashboard/ui/minestrip/minestrip.css", 9),
    ("tints", "dashboard/ui/mytickets/mytickets.css", 1),
    ("tints", "dashboard/ui/nextround/nextround.css", 6),
    ("tints", "dashboard/ui/prrow/prrow.css", 6),
    ("tints", "dashboard/ui/questions/questions.css", 3),
    ("tints", "dashboard/ui/reviewrail/reviewrail.css", 2),
    ("tints", "dashboard/ui/rulegrid/rulegrid.css", 9),
    ("tints", "dashboard/ui/rules/rules.css", 3),
    ("tints", "dashboard/ui/sessionscreen/sessionscreen.css", 4),
    ("tints", "dashboard/ui/sessionview/sessionview.css", 1),
    ("tints", "dashboard/ui/settingsframe/settingsframe.css", 2),
    ("tints", "dashboard/ui/shell/shell.css", 13),
    ("tints", "dashboard/ui/startdialog/startdialog.css", 1),
    ("tints", "dashboard/ui/statemap/mapdiagram.css", 9),
    ("tints", "dashboard/ui/statemap/statemap.css", 10),
    ("tints", "dashboard/ui/tabbar/tabbar.css", 3),
    ("tints", "dashboard/ui/ticketcard/ticketcard.css", 3),
    ("tints", "dashboard/ui/ticketchat/ticketchat.css", 1),
    ("tints", "dashboard/ui/ticketgroups/ticketgroups.css", 2),
    ("tints", "dashboard/ui/ticketsubs/ticketsubs.css", 1),
    ("spacing", "crates/features/pages/templates/help.css", 1),
    ("spacing", "crates/features/pages/templates/pages.css", 8),
    ("spacing", "crates/features/pages/templates/pieces.css", 16),
    ("spacing", "crates/features/pages/templates/setup.css", 44),
    ("spacing", "dashboard/common.css", 34),
    ("spacing", "dashboard/gallery.html", 4),
    ("spacing", "dashboard/index.html", 146),
    ("spacing", "dashboard/ui/answerbox/answerbox.css", 5),
    ("spacing", "dashboard/ui/askrow/askrow.css", 1),
    ("spacing", "dashboard/ui/bandfold/bandfold.css", 3),
    ("spacing", "dashboard/ui/busyask/busyask.css", 5),
    ("spacing", "dashboard/ui/cardbar/cardbar.css", 10),
    ("spacing", "dashboard/ui/cardsteps/cardsteps.css", 7),
    ("spacing", "dashboard/ui/caret/caret.css", 1),
    ("spacing", "dashboard/ui/chat/chat.css", 32),
    ("spacing", "dashboard/ui/chat/chattext.css", 6),
    ("spacing", "dashboard/ui/checksteps/checksteps.css", 18),
    ("spacing", "dashboard/ui/ci/ci.css", 3),
    ("spacing", "dashboard/ui/cidot/cidot.css", 3),
    ("spacing", "dashboard/ui/criteria/criteria.css", 6),
    ("spacing", "dashboard/ui/didpanel/didpanel.css", 18),
    ("spacing", "dashboard/ui/draftfold/draftfold.css", 5),
    ("spacing", "dashboard/ui/draftpreview/draftpreview.css", 11),
    ("spacing", "dashboard/ui/dropdown/dropdown.css", 4),
    ("spacing", "dashboard/ui/duration/duration.css", 4),
    ("spacing", "dashboard/ui/findings/findings.css", 23),
    ("spacing", "dashboard/ui/fold/fold.css", 1),
    ("spacing", "dashboard/ui/groupcard/groupcard.css", 7),
    ("spacing", "dashboard/ui/handedwhat/handedwhat.css", 4),
    ("spacing", "dashboard/ui/headerfit/headerfit.css", 1),
    ("spacing", "dashboard/ui/health/health.css", 8),
    ("spacing", "dashboard/ui/heldpass/heldpass.css", 2),
    ("spacing", "dashboard/ui/instructions/instructions.css", 10),
    ("spacing", "dashboard/ui/itemwords/itemwords.css", 7),
    ("spacing", "dashboard/ui/jiracomment/jiracomment.css", 21),
    ("spacing", "dashboard/ui/jiracomments/jiracomments.css", 3),
    ("spacing", "dashboard/ui/logrow/logrow.css", 3),
    ("spacing", "dashboard/ui/logsheet/logsheet.css", 15),
    ("spacing", "dashboard/ui/merged/merged.css", 2),
    ("spacing", "dashboard/ui/mergedlist/mergedlist.css", 11),
    ("spacing", "dashboard/ui/mineflow/mineflow.css", 9),
    ("spacing", "dashboard/ui/minemove/minemove.css", 4),
    ("spacing", "dashboard/ui/mineopen/mineopen.css", 11),
    ("spacing", "dashboard/ui/mineparts/mineparts.css", 9),
    ("spacing", "dashboard/ui/minerow/minerow.css", 16),
    ("spacing", "dashboard/ui/minestrip/minestrip.css", 7),
    ("spacing", "dashboard/ui/modelweek/modelweek.css", 5),
    ("spacing", "dashboard/ui/mytickets/mytickets.css", 23),
    ("spacing", "dashboard/ui/needsyou/needsyou.css", 2),
    ("spacing", "dashboard/ui/newticket/newticket.css", 2),
    ("spacing", "dashboard/ui/nextround/nextround.css", 7),
    ("spacing", "dashboard/ui/owner/owner.css", 3),
    ("spacing", "dashboard/ui/pager/pager.css", 3),
    ("spacing", "dashboard/ui/pickmenu/pickmenu.css", 21),
    ("spacing", "dashboard/ui/prrow/prrow.css", 30),
    ("spacing", "dashboard/ui/questions/questions.css", 23),
    ("spacing", "dashboard/ui/queuerow/queuerow.css", 3),
    ("spacing", "dashboard/ui/readyfold/readyfold.css", 6),
    ("spacing", "dashboard/ui/rebase/rebase.css", 6),
    ("spacing", "dashboard/ui/recent/recent.css", 1),
    ("spacing", "dashboard/ui/repos/repos.css", 1),
    ("spacing", "dashboard/ui/reviewline/reviewline.css", 9),
    ("spacing", "dashboard/ui/reviewmodels/reviewmodels.css", 3),
    ("spacing", "dashboard/ui/reviewrail/reviewrail.css", 6),
    ("spacing", "dashboard/ui/rulegrid/rulegrid.css", 9),
    ("spacing", "dashboard/ui/rules/rules.css", 23),
    ("spacing", "dashboard/ui/sessionline/sessionline.css", 3),
    ("spacing", "dashboard/ui/sessionlink/sessionlink.css", 1),
    ("spacing", "dashboard/ui/sessions/sessions.css", 7),
    ("spacing", "dashboard/ui/sessionview/sessionview.css", 5),
    ("spacing", "dashboard/ui/settingsfoot/settingsfoot.css", 8),
    ("spacing", "dashboard/ui/settingsframe/settingsframe.css", 35),
    ("spacing", "dashboard/ui/settingstools/settingstools.css", 3),
    ("spacing", "dashboard/ui/shell/shell.css", 28),
    ("spacing", "dashboard/ui/shutdown/shutdown.css", 7),
    ("spacing", "dashboard/ui/sidechat/sidechat.css", 1),
    ("spacing", "dashboard/ui/startdialog/startdialog.css", 5),
    ("spacing", "dashboard/ui/statemap/mapdiagram.css", 6),
    ("spacing", "dashboard/ui/statemap/mapzoom.css", 2),
    ("spacing", "dashboard/ui/statemap/statemap.css", 19),
    ("spacing", "dashboard/ui/switchhelp/switchhelp.css", 3),
    ("spacing", "dashboard/ui/tabbar/tabbar.css", 3),
    ("spacing", "dashboard/ui/tabjump/tabjump.css", 2),
    ("spacing", "dashboard/ui/teamcomments/teamcomments.css", 4),
    ("spacing", "dashboard/ui/thememenu/thememenu.css", 6),
    ("spacing", "dashboard/ui/thread/thread.css", 6),
    ("spacing", "dashboard/ui/ticketcard/ticketcard.css", 14),
    ("spacing", "dashboard/ui/ticketchat/ticketchat.css", 3),
    ("spacing", "dashboard/ui/ticketgroups/ticketgroups.css", 7),
    ("spacing", "dashboard/ui/ticketneeded/ticketneeded.css", 7),
    ("spacing", "dashboard/ui/ticketside/ticketside.css", 7),
    ("spacing", "dashboard/ui/tourpick/tourpick.css", 3),
    ("spacing", "dashboard/ui/waitmark/waitmark.css", 5),
    ("spacing", "dashboard/ui/whatsnew/whatsnew.css", 6),
    ("spacing", "dashboard/ui/wordpick/wordpick.css", 1),
    ("spacing", "dashboard/ui/workers/workers.css", 7),
    ("buttons", "dashboard/common.css", 2),
    ("buttons", "dashboard/index.html", 19),
    ("buttons", "dashboard/ui/cardbar/cardbar.css", 9),
    ("buttons", "dashboard/ui/cardsteps/cardsteps.css", 2),
    ("buttons", "dashboard/ui/chat/chat.css", 7),
    ("buttons", "dashboard/ui/didpanel/didpanel.css", 1),
    ("buttons", "dashboard/ui/dropdown/dropdown.css", 6),
    ("buttons", "dashboard/ui/findings/findings.css", 1),
    ("buttons", "dashboard/ui/headerfit/headerfit.css", 1),
    ("buttons", "dashboard/ui/itemwords/itemwords.css", 1),
    ("buttons", "dashboard/ui/mergedlist/mergedlist.css", 2),
    ("buttons", "dashboard/ui/minemove/minemove.css", 3),
    ("buttons", "dashboard/ui/mytickets/mytickets.css", 1),
    ("buttons", "dashboard/ui/nextround/nextround.css", 2),
    ("buttons", "dashboard/ui/pager/pager.css", 3),
    ("buttons", "dashboard/ui/pickmenu/pickmenu.css", 3),
    ("buttons", "dashboard/ui/prrow/prrow.css", 1),
    ("buttons", "dashboard/ui/queuerow/queuerow.css", 1),
    ("buttons", "dashboard/ui/rebase/rebase.css", 1),
    ("buttons", "dashboard/ui/sessions/sessions.css", 1),
    ("buttons", "dashboard/ui/tabbar/tabbar.css", 2),
    ("buttons", "dashboard/ui/thememenu/thememenu.css", 1),
    ("buttons", "dashboard/ui/wordpick/wordpick.css", 2),
];
