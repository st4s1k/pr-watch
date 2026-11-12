//! The page's own rules, checked on its files while the page stays (they were the old `test_architecture.py`'s):
//! components reach the server only through `ui/api.js`, take colours from the tokens, draw no shadow DOM, no system
//! select and no second help circle, and write htm's `${…}`, never JSX's `{…}`. Read straight from `dashboard/`.
//! The look guards (DECISIONS, "Sizes, colours and spacing come only from shared tokens"): sizes, colours, corners,
//! tints, spacing, row states, buttons, folds and layers each have one home, read by `rawlooks.rs`. What older code
//! still writes raw is counted per file in `KEPT`, and a count only goes down.
//! The look page (DECISIONS, "The app's look has one page of rules"): `dev/specs/design-system.md` indexes the look
//! entries, its first readers name it, and the rules code can check are held on the bars in `VIEWS`, the closed My PRs
//! row and the dialogs' feet, read by `lookpage.rs`.
use crate::common::server::Server;
use crate::common::PRW;
use crate::lookpage;
use crate::rawlooks;
use std::fs;
use std::path::{Path, PathBuf};
use testkit::Sandbox;

/// The repo's top folder.
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn dashboard() -> PathBuf {
    root().join("dashboard")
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
    let templates = root().join(TEMPLATES);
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

/// A repo file's text, by its path from the repo's top.
fn repo_text(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The look page.
const LOOK_PAGE: &str = "dev/specs/design-system.md";

/// The DECISIONS entries the look page must index, by title: the item's 32 and the page's own entry.
const INDEX: [&str; 33] = [
    "Sizes, colours and spacing come only from shared tokens",
    "Corners come in three sizes, 8 / 6 / 4 px, or round",
    "The page's fonts are shipped and served without the token",
    "Themes come in families",
    "Settings and the dialogs are look A's surface",
    "The other panels and the menus are look A too",
    "No pill rows",
    "PR Watch feels like a Mac app",
    "The dashboard is built from components",
    "CSS: plain modern CSS, no Sass",
    "A component gallery",
    "Every close mark is one SVG X",
    "A tooltip sits at the end of the page",
    "Cards are calm",
    "A PR card's controls are in one bar",
    "Others' PRs are two-line rows like GitHub's",
    "Each PR band folds at its heading",
    "Every row of a list is shown",
    "A folded row lights up a little under the mouse",
    "One caret for every fold",
    "A fold's content starts after its chevron",
    "A band has no line under its chevron",
    "My PRs: a colour and a word per state",
    "A My PRs card says Not ready",
    "A step whose session works breathes",
    "My tickets colours a status by Jira's kind of status",
    "Every destructive button looks like Power",
    "Every dangerous action asks first",
    "My tickets starts the work, My PRs runs it",
    "My tickets: one click opens one card",
    "My PRs and My tickets jump to each other with a button",
    "The maintainer checks the look; builds take no screenshots",
    "The app's look has one page of rules",
];

/// A button of a bar: its file under `dashboard/`, a text only that button holds, and, where its class comes in as
/// an argument, the call that passes it.
type Button = (&'static str, &'static str, Option<&'static str>);

/// A view whose bar is checked: its name, the bar's call as (file under `dashboard/`, exact text), its buttons.
type View = (
    &'static str,
    (&'static str, &'static str),
    &'static [&'static [Button]],
);

/// A review session's Stop and a paused one's Go first: both PR bars draw them.
const SESSION_BUTTONS: &[Button] = &[
    (
        "ui/sessionline/sessionline.js",
        "data-bg-act=\"review-stop\"",
        None,
    ),
    (
        "ui/queuerow/queuerow.js",
        "data-bg-act=\"review-resume\"",
        Some("resume(pr, \""),
    ),
];

/// The chat button of a card's bar.
const CHAT_BUTTON: Button = ("ui/groupcard/groupcard.js", "data-chatkey=", None);

/// The views whose bars follow the look by weight. A bar whose parts change fails its call's text: list its buttons
/// here again. Only the buttons of the bar's `main` are read, not the switches, the menu's rows or Next's box.
const VIEWS: &[View] = &[
    (
        "My PRs card",
        (
            "ui/minecard/minecard.js",
            "main: chat + mineButton(pr, s, true) + session.main + stateMap.prLink(pr)",
        ),
        &[
            &[
                CHAT_BUTTON,
                ("index.html", "data-revmine=", None),
                ("ui/statemap/statemap.js", "data-map=\"${esc(map)}\"", None),
            ],
            SESSION_BUTTONS,
        ],
    ),
    (
        "A teammate's card",
        (
            "index.html",
            "main: approveButton.html(pr, locks) + approveButton.again(pr, locks) + reviewNowHtml(pr, asked, \"Review now\") + quietMove.link(pr) + rl.did + session.main",
        ),
        &[
            &[
                ("ui/approve/approve.js", "data-approve=", None),
                ("index.html", "data-revnow=", None),
                ("ui/quietmove/quietmove.js", "data-toquiet=", None),
                ("ui/quietmove/quietmove.js", "data-fromquiet=", None),
                ("ui/cardsteps/cardsteps.js", "data-csdid=", None),
                ("ui/nextround/nextround.js", "data-roundskip=", None),
            ],
            SESSION_BUTTONS,
        ],
    ),
    (
        "A ticket's group card",
        (
            "ui/groupcard/groupcard.js",
            "main: chat(key, true) + (local && c.term ? terminal(key, \"linkbtn\") : \"\") + (c.stop ? stop(key, \"linkbtn danger stop\") : \"\")",
        ),
        &[&[
            CHAT_BUTTON,
            ("ui/groupcard/groupcard.js", "data-term=", Some("terminal(key, \"")),
            ("ui/groupcard/groupcard.js", "data-tgstop=", Some("stop(key, \"")),
        ]],
    ),
];

/// The views that wait for their own item, as (view, item id): not checked, so their boxes of today do not fail.
/// The item takes its row away and adds the view to `VIEWS`.
const WAITING: [(&str, &str); 1] = [("My tickets", "mytickets-row-words")];

/// A view's buttons with their file's text.
fn buttons_of(view: &View) -> Vec<(String, &'static str, Option<&'static str>)> {
    view.2
        .iter()
        .flat_map(|group| group.iter())
        .map(|(file, needle, class_from)| {
            (
                repo_text(&format!("dashboard/{file}")),
                *needle,
                *class_from,
            )
        })
        .collect()
}

#[test]
fn the_look_page_indexes_the_decisions_entries() {
    let page = repo_text(LOOK_PAGE);
    let decisions = repo_text("DECISIONS.md");
    let titles = lookpage::titles(&page);
    for title in &titles {
        let entries = lookpage::headings(&decisions, title);
        assert_eq!(entries, 1, "\"{title}\" on {LOOK_PAGE} is the title of {entries} DECISIONS entries: write the entry's title of today");
    }
    for title in INDEX {
        assert!(
            titles.iter().any(|t| t == title),
            "{LOOK_PAGE} lost \"{title}\""
        );
    }
}

#[test]
fn the_first_readers_name_the_look_page() {
    let page = LOOK_PAGE.trim_start_matches("dev/"); // the runner's prompt writes it from the tools' folder
    for reader in [
        "dev/agents/mockup.md",
        "dev/skills/ux-check/SKILL.md",
        "dev/runner/prompt.md",
        "dev/runner/prompt-plan.md",
    ] {
        assert!(
            lookpage::names_the_page(&repo_text(reader), page),
            "{reader} no longer reads {LOOK_PAGE} first"
        );
    }
}

#[test]
fn a_closed_my_prs_row_holds_no_action() {
    let faults = lookpage::row_faults(&repo_text(&format!("{TEMPLATES}/my_prs.html")));
    assert!(
        faults.is_empty(),
        "a folded PR row carries no action, its click opens the card:\n{}",
        faults.join("\n")
    );
}

#[test]
fn a_bar_never_draws_stop_and_resume_together() {
    for view in VIEWS {
        let labels: Vec<String> = buttons_of(view)
            .iter()
            .flat_map(|(text, needle, call)| lookpage::label(text, needle, *call))
            .collect();
        assert!(
            !lookpage::stop_beside_resume(&labels),
            "{}: Stop and Resume are both in its bar's source: show they share one slot on the drawn bar (item session-stop-resume)",
            view.0
        );
    }
}

#[test]
fn a_bars_buttons_follow_their_weight() {
    for view in VIEWS {
        let (name, (file, call), _) = view;
        assert!(
            WAITING.iter().all(|(waiting, _)| waiting != name),
            "{name} is checked and waits at once"
        );
        assert!(
            repo_text(&format!("dashboard/{file}")).contains(call),
            "{name}: the bar's parts changed: list its buttons in VIEWS"
        );
        let classes: Vec<String> = buttons_of(view)
            .iter()
            .flat_map(|(text, needle, class_from)| lookpage::classes(text, needle, *class_from))
            .collect();
        let faults = lookpage::bar_faults(name, &classes);
        assert!(
            faults.is_empty(),
            "a button's look follows its weight:\n{}",
            faults.join("\n")
        );
    }
}

#[test]
fn a_dialogs_main_button_is_last_and_a_box() {
    let index = repo_text("dashboard/index.html");
    let mut faults = lookpage::foot_faults("dashboard/index.html", &index);
    faults.extend(lookpage::foot_faults(
        "dashboard/common.js",
        &repo_text("dashboard/common.js"),
    ));
    for (name, text) in ui("js") {
        faults.extend(lookpage::foot_faults(&format!("dashboard/{name}"), &text));
    }
    assert!(
        faults.is_empty(),
        "a dialog's main button is the last, at the right:\n{}",
        faults.join("\n")
    );
    let ask = index
        .split_once("function ask(")
        .and_then(|(_, rest)| rest.split_once("function finish("))
        .expect("the page's ask()")
        .0;
    assert!(
        !ask.contains("linkbtn"),
        "ask() draws a dialog's buttons as boxes, never as blue words"
    );
}

#[test]
fn a_planted_break_of_each_look_rule_is_named() {
    let decisions = "- **Cards are calm.** Each thing once.\n- **(Retired) No pill rows.** Gone.\n";
    assert_eq!(lookpage::headings(decisions, "Cards are calm"), 1);
    assert_eq!(
        lookpage::headings(decisions, "Cards are loud"),
        0,
        "a made-up title"
    );
    assert_eq!(
        lookpage::headings(decisions, "No pill rows"),
        0,
        "a retired entry"
    );
    assert_eq!(
        lookpage::titles("- \"Cards are calm\": each thing once.\n"),
        ["Cards are calm"]
    );

    assert!(lookpage::names_the_page(
        "Read `dev/specs/design-system.md` first.",
        "specs/design-system.md"
    ));
    assert!(
        !lookpage::names_the_page("Run the ux-check skill first.", "specs/design-system.md"),
        "a prompt without the line"
    );

    let row = |extra: &str| {
        format!("<div class=\"top\"><button class=\"caret\"></button><a class=\"pnum\" href=\"u\">#1</a>{extra}\n<div class=\"ptime\"></div></div>\n<button class=\"small\">below the row</button>")
    };
    assert!(lookpage::row_faults(&row("")).is_empty());
    assert_eq!(
        lookpage::row_faults(&row("<button class=\"small\">Go</button>")),
        ["a button on the closed row: <button class=\"small\">"]
    );
    assert_eq!(
        lookpage::row_faults(&row("<a href=\"x\">")),
        ["a link on the closed row: <a href=\"x\">"]
    );

    let classes = |list: &[&str]| list.iter().map(|c| c.to_string()).collect::<Vec<_>>();
    assert!(lookpage::bar_faults(
        "v",
        &classes(&["linkbtn", "primary", "stages small", "linkbtn danger stop"])
    )
    .is_empty());
    assert_eq!(
        lookpage::bar_faults("v", &classes(&["linkbtn", "primary", "primary"])),
        ["v: a second filled box"]
    );
    assert_eq!(
        lookpage::bar_faults("v", &classes(&["small"])),
        ["v: a plain box (class \"small\")"]
    );
    assert_eq!(
        lookpage::bar_faults("v", &lookpage::classes("no button here", "data-x=", None)),
        ["v: its source moved: point the row at its new file"]
    );
    let passed =
        "const go = cls => `<button class=\"${cls}\" data-x=\"1\">Go</button>`; go(\"linkbtn go\")";
    assert_eq!(
        lookpage::classes(passed, "data-x=", Some("go(\"")),
        ["linkbtn go"]
    );
    assert_eq!(
        lookpage::classes(
            "<button class=\"mi${d ? \" danger\" : \"\"} x\" data-x>",
            "data-x",
            None
        ),
        ["mi x"]
    );

    assert_eq!(
        lookpage::foot_faults(
            "a.js",
            "ask({\n  buttons: [{label: \"Go\", primary: true}, {label: \"Cancel\"}]})"
        ),
        ["a.js:2: a dialog's main button is not the last"]
    );
    assert!(lookpage::foot_faults(
        "a.js",
        "buttons: [{label: \"Cancel\"}, {label: \"Go\", primary: true}]"
    )
    .is_empty());
    assert_eq!(
        lookpage::foot_faults(
            "a.js",
            "const buttons = [{label: \"Stop\", danger: true}, {label: \"Cancel\"}];"
        )
        .len(),
        1
    );

    let labels = |source: &str| lookpage::label(source, "data-s", Some("go(pr, \""));
    assert!(lookpage::stop_beside_resume(&labels(
        "<button data-s=\"1\">Stop</button><button data-s=\"2\">Resume</button>"
    )));
    assert!(!lookpage::stop_beside_resume(&labels(
        "<button data-s=\"1\">Stop</button>"
    )));
    let passed = "const go = (pr, cls, label) => `<button class=\"${cls}\" data-s>${label}</button>`;\n<button data-s=\"1\">Stop</button> go(pr, \"linkbtn\", \"Resume\") go(pr, cls, \"Pause\")";
    assert_eq!(
        labels(passed),
        ["Resume", "Stop"],
        "a label passed as an argument is read at its call"
    );
    assert!(lookpage::stop_beside_resume(&labels(passed)));
}
