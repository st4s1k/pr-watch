//! The htmx pages end to end (part 1 of the first run, Settings and install): Settings' sections with their Advanced
//! folds, the templates from their folder and from the packed copy, the live reload and the page's small memory.
//! `prw` runs as a program in the testkit's sandbox; the test speaks plain HTTP to it.
use crate::common;

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::pages::{is_open, names, page};
use common::server::{request, Reply, Server};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const LIVE: &str = "/_tower-livereload/event-stream";
const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");

fn templates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../features/pages/templates")
}

/// A copy of the templates folder in the sandbox, which a test may edit.
fn copy_of_templates(s: &Sandbox) -> PathBuf {
    let copy = s.home().join("templates");
    fs::create_dir_all(&copy).unwrap();
    for entry in fs::read_dir(templates()).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
    }
    copy
}

/// A fold's toggle as htmx sends it: a form post from the page's own origin.
fn toggle(server: &Server, section: &str, open: &str) -> Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let path = format!("/settings/{section}/fold?t={}", server.token);
    let headers = [("Origin", origin.as_str()), ("HX-Request", "true"), FORM];
    server.ask("POST", &path, &headers, &format!("open={open}"))
}

#[test]
fn settings_shows_each_section_s_table_names_in_their_folds_and_the_fold_is_remembered() {
    let s = Sandbox::new(PRW);
    let server = Server::start(&s, &[]);

    for section in prw_pages::sections::SECTIONS {
        let key = section.key;
        let reply = page(&server, &format!("/settings/{key}"));
        assert_eq!(reply.code, 200, "{key}: {}", reply.body);
        // A Jira setting is one "Needs Jira" line, or none, in a sandbox without Jira: `names` skips the line.
        let want = |advanced: bool| {
            let mut names: Vec<String> = prw_pages::table::of_section(key)
                .filter(|s| s.advanced == advanced && !s.jira)
                .map(|s| s.name.to_string())
                .collect();
            names.sort();
            names
        };
        let (mut outside, mut inside) = names(&reply.body);
        outside.sort();
        inside.sort();
        assert_eq!((outside, inside), (want(false), want(true)), "{key}");
        assert!(!is_open(&reply.body), "{key}: a fold is closed at first");
        assert!(reply.body.contains(&format!(r#"id="section-{key}""#)));
        assert!(!reply.body.contains("localStorage"), "{key}");
    }
    let tour = page(&server, "/settings/reviews").body;
    assert!(tour.contains(r#"id="advanced-reviews""#));
    assert_eq!(page(&server, "/settings/nowhere").code, 404);
    assert_eq!(page(&server, "/settings").code, 303);

    // The toggle opens it, the next GET renders it open, a second request closes it.
    let opened = toggle(&server, "reviews", "1");
    assert_eq!(opened.code, 200, "{}", opened.body);
    assert!(opened.body.contains(r#""open": "0""#), "{}", opened.body);
    assert!(is_open(&page(&server, "/settings/reviews").body));
    assert!(!is_open(&page(&server, "/settings/general").body));
    assert_eq!(toggle(&server, "reviews", "maybe").code, 400);
    assert_eq!(toggle(&server, "nowhere", "1").code, 404);
    // It is the same on the phone's address, and it is still open after prw serve stops and starts again.
    server.stop();
    let server = Server::start(&s, &[]);
    assert!(is_open(&page(&server, "/settings/reviews").body));
    assert_eq!(toggle(&server, "reviews", "0").code, 200);
    assert!(!is_open(&page(&server, "/settings/reviews").body));
    assert_eq!(toggle(&server, "reviews", "1").code, 200);
    let origin = [("Origin", "http://evil.example"), FORM];
    let path = format!("/settings/reviews/fold?t={}", server.token);
    assert_eq!(server.ask("POST", &path, &origin, "open=0").code, 403);
    server.stop();
    phone_sees_it_open(&s);
}

/// The phone's listener (::1 stands for the computer's address here) shows the fold the Mac opened.
fn phone_sees_it_open(s: &Sandbox) {
    let network = s.state().join("network.json");
    fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let env = [
        ("PRW_NETWORK", net.as_str()),
        ("PRW_PHONE_CLIENTS", "::1/128"),
    ];
    let server = Server::start(s, &env);
    let on = server.api("POST", "/api/phone", &json!({"on": true}));
    assert_eq!(on.code, 200, "{}", on.body);
    let to = format!("[::1]:{}", server.port);
    let path = format!("/settings/reviews?t={}", server.token);
    let reply = request(&to, &to, "GET", &path, &[], "");
    assert_eq!(reply.code, 200, "{}", reply.body);
    assert!(is_open(&reply.body), "the phone shares the Mac's memory");
    server.stop();
}

/// How long a wait for the folder's watcher lasts. Its events come late on macOS (5.3 s on a quiet Mac, 2026-11-20,
/// longer under the full run); the bound only ends a broken run. Three waits stay under nextest's 180 s limit.
const LAG: Duration = Duration::from_secs(45);

/// The live reload's stream, read without the token: its first line, then what comes after `change` ran. The folder's
/// watcher starts inside the first page's request, so it is up before `change` is written once, on the stream's first
/// line; the read lasts until the stream says "reload" or `LAG` passes.
fn stream_after(server: &Server, change: impl Fn()) -> String {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{}", server.port)).unwrap();
    let host = format!("127.0.0.1:{}", server.port);
    write!(stream, "GET {LIVE} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let mut seen = String::new();
    let mut changed = false;
    let ends = Instant::now() + LAG;
    while Instant::now() < ends && !seen.contains("event: reload") {
        let mut chunk = [0u8; 1024];
        if let Ok(n) = stream.read(&mut chunk) {
            seen.push_str(&String::from_utf8_lossy(&chunk[..n]));
        }
        if !changed && seen.contains("event: init") {
            change();
            changed = true;
        }
    }
    seen
}

/// The page, asked again until `done` holds or `LAG` passes: the folder's watcher picks an edit up a moment after the
/// write, longer under load.
fn page_until(server: &Server, path: &str, done: impl Fn(&Reply) -> bool) -> Reply {
    let ends = Instant::now() + LAG;
    loop {
        let reply = page(server, path);
        if done(&reply) || Instant::now() >= ends {
            return reply;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn templates_from_the_folder_the_packed_copy_and_the_live_reload() {
    let s = Sandbox::new(PRW);
    let copy = copy_of_templates(&s);
    let folder = copy.to_string_lossy().into_owned();
    let server = Server::start(&s, &[("PRW_TEMPLATES", &folder)]);

    // From the folder: the page carries the live reload's script; a template edited in the copy shows on the next
    // request with no restart, and the stream says "reload" once.
    let before = page(&server, "/settings/general").body;
    assert!(before.contains("data-event-stream"), "a folder is watched");
    assert!(!before.contains("<h1>Edited"));
    let file = copy.join("settings_main.html");
    let edited_text = fs::read_to_string(&file)
        .unwrap()
        .replace("<h1>", "<h1>Edited ");
    let reload = stream_after(&server, || {
        fs::write(&file, &edited_text).unwrap();
    });
    assert!(reload.contains("event: reload"), "{reload}");
    let edited = page_until(&server, "/settings/general", |r| {
        r.body.contains("<h1>Edited General")
    });
    assert!(edited.body.contains("<h1>Edited General"));
    // An htmx answer carries no script; the old page has none either.
    assert!(!toggle(&server, "general", "1")
        .body
        .contains("tower-livereload"));
    assert!(!page(&server, "/").body.contains("tower-livereload"));

    // A name the code does not give fails the render, never a blank.
    let file = copy.join("settings.html");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, text.replace("Take the tour", "{{ nothere }}")).unwrap();
    let typo = page_until(&server, "/settings/general", |r| r.code == 500);
    assert_eq!(typo.code, 500, "{}", typo.body);
    assert!(typo.body.contains("nothere"), "{}", typo.body);
    server.stop();

    // The packed copy: the same pages, no live-reload script, no stream.
    let server = Server::start(&s, &[("PRW_TEMPLATES", "embedded")]);
    for section in prw_pages::sections::SECTIONS {
        let key = section.key;
        let reply = page(&server, &format!("/settings/{key}"));
        assert_eq!(reply.code, 200, "{key}: {}", reply.body);
        assert!(!reply.body.contains("tower-livereload"), "{key}");
        assert!(!reply.body.contains("data-event-stream"), "{key}");
    }
    assert_eq!(server.get(LIVE).code, 403, "no stream without a folder");
    assert_eq!(page(&server, "/vendor/htmx.js").code, 200);
    server.stop();
}

mod page_rules {
    //! The page's own rules, checked on its files while the page stays (they were the old `test_architecture.py`'s):
    //! components reach the server only through `ui/api.js`, take colours from the tokens, draw no shadow DOM, no system
    //! select and no second help circle, and write htm's `${…}`, never JSX's `{…}`. Read straight from `dashboard/`.
    //! The look guards (DECISIONS, "Sizes, colours and spacing come only from shared tokens"): sizes, colours, corners,
    //! tints, spacing, row states, buttons, folds and layers each have one home, read by `pages.rs`'s block `rawlooks`. What older code
    //! still writes raw is counted per file in `KEPT`, and a count only goes down.
    //! The look page (DECISIONS, "The app's look has one page of rules"): `dev/specs/design-system.md` indexes the look
    //! entries, its first readers name it, and the rules code can check are held on the bars in `VIEWS`, the closed My PRs
    //! row and the dialogs' feet, read by `pages.rs`'s block `lookpage`.
    use crate::common::server::Server;
    use crate::common::PRW;
    use crate::pages::lookpage;
    use crate::pages::rawlooks;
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

    /// Classes that two parts style alone on 2026-11-14. A name only leaves this list.
    const SHARED: [&str; 3] = ["onerow", "s2", "tkcard"];

    /// The part of a stylesheet: the folder after `ui/` (a part's files are one part).
    fn part(name: &str) -> &str {
        name.strip_prefix("ui/")
            .unwrap_or(name)
            .split('/')
            .next()
            .unwrap_or(name)
    }

    #[test]
    fn a_bare_class_is_styled_by_one_part() {
        let mut owners: std::collections::BTreeMap<String, std::collections::BTreeSet<&str>> =
            Default::default();
        let sheets = ui("css");
        for (name, css) in &sheets {
            for class in rawlooks::bare_classes(css) {
                owners.entry(class).or_default().insert(part(name));
            }
        }
        let mut faults = Vec::new();
        for (class, parts) in &owners {
            let shared = SHARED.contains(&class.as_str());
            if parts.len() > 1 && !shared {
                let parts: Vec<&str> = parts.iter().copied().collect();
                faults.push(format!(
                    "`.{class}` is styled alone by {}. Give one part its own name.",
                    parts.join(", ")
                ));
            }
        }
        for class in SHARED {
            if owners.get(class).is_none_or(|parts| parts.len() < 2) {
                faults.push(format!(
                    "`.{class}` is styled alone by one part only: drop it from SHARED."
                ));
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    #[test]
    fn a_planted_bare_class_is_found() {
        let found = rawlooks::bare_classes(".a { } .b .c { } .d, .e:hover { }  (x) { .f { } }");
        let want: std::collections::BTreeSet<String> = ["a", "d", "f"].map(String::from).into();
        assert_eq!(found, want);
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
        for path in ["/", "/ui-kit"] {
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
    ("tints", "dashboard/ui/findings/criteria.css", 1),
    ("tints", "dashboard/ui/didpanel/didpanel.css", 3),
    ("tints", "dashboard/ui/draftfold/draftfold.css", 1),
    ("tints", "dashboard/ui/findings/findings.css", 1),
    ("tints", "dashboard/ui/minerow/minerow.css", 2),
    ("tints", "dashboard/ui/minestrip/minestrip.css", 9),
    ("tints", "dashboard/ui/mytickets/mytickets.css", 1),
    ("tints", "dashboard/ui/nextround/nextround.css", 6),
    ("tints", "dashboard/ui/prrow/prrow.css", 6),
    ("tints", "dashboard/ui/questions/questions.css", 2),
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
    ("spacing", "dashboard/index.html", 145),
    ("spacing", "dashboard/ui/answerbox/answerbox.css", 5),
    ("spacing", "dashboard/ui/askrow/askrow.css", 1),
    ("spacing", "dashboard/ui/bandfold/bandfold.css", 3),
    ("spacing", "dashboard/ui/busyask/busyask.css", 5),
    ("spacing", "dashboard/ui/cardbar/cardbar.css", 10),
    ("spacing", "dashboard/ui/cardsteps/cardsteps.css", 7),
    ("spacing", "dashboard/ui/caret/caret.css", 1),
    ("spacing", "dashboard/ui/chat/chat.css", 31),
    ("spacing", "dashboard/ui/chat/chattext.css", 6),
    ("spacing", "dashboard/ui/checksteps/checksteps.css", 18),
    ("spacing", "dashboard/ui/ci/ci.css", 3),
    ("spacing", "dashboard/ui/cidot/cidot.css", 3),
    ("spacing", "dashboard/ui/findings/criteria.css", 6),
    ("spacing", "dashboard/ui/didpanel/didpanel.css", 18),
    ("spacing", "dashboard/ui/draftfold/draftfold.css", 5),
    ("spacing", "dashboard/ui/dropdown/dropdown.css", 4),
    ("spacing", "dashboard/ui/duration/duration.css", 4),
    ("spacing", "dashboard/ui/findings/findings.css", 23),
    ("spacing", "dashboard/ui/fold/fold.css", 1),
    ("spacing", "dashboard/ui/groupcard/groupcard.css", 7),
    ("spacing", "dashboard/ui/mineopen/handedwhat.css", 4),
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
    ("spacing", "dashboard/ui/mergedlist/mergedlist.css", 10),
    ("spacing", "dashboard/ui/mineflow/mineflow.css", 9),
    ("spacing", "dashboard/ui/minemove/minemove.css", 4),
    ("spacing", "dashboard/ui/mineopen/mineopen.css", 11),
    ("spacing", "dashboard/ui/mineparts/mineparts.css", 9),
    ("spacing", "dashboard/ui/minerow/minerow.css", 16),
    ("spacing", "dashboard/ui/minestrip/minestrip.css", 7),
    ("spacing", "dashboard/ui/modelweek/modelweek.css", 5),
    ("spacing", "dashboard/ui/mytickets/mytickets.css", 22),
    ("spacing", "dashboard/ui/needsyou/needsyou.css", 2),
    ("spacing", "dashboard/ui/newticket/newticket.css", 2),
    ("spacing", "dashboard/ui/nextround/nextround.css", 7),
    ("spacing", "dashboard/ui/owner/owner.css", 3),
    ("spacing", "dashboard/ui/pager/pager.css", 3),
    ("spacing", "dashboard/ui/pickmenu/pickmenu.css", 21),
    ("spacing", "dashboard/ui/prrow/prrow.css", 27),
    ("spacing", "dashboard/ui/questions/questions.css", 16),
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
    ("spacing", "dashboard/ui/statemap/statemap.css", 12),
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
        "A UI kit",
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
            "main: chat + v.button(pr, s) + session.main + stateMap.prLink(pr)",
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
        let decisions =
            "- **Cards are calm.** Each thing once.\n- **(Retired) No pill rows.** Gone.\n";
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
}

mod lookpage {
    //! The reading behind `pages.rs`'s block `page_rules` checks of the look page, `dev/specs/design-system.md` (DECISIONS, "The app's
    //! look has one page of rules"). Each function reads a text it is given and names what breaks a rule: a title with
    //! no entry, an action on a closed row, a button whose look does not follow its weight, a dialog's main button
    //! that is not the last. No file is read here.

    /// Every text between two double quotes of the page: the titles it indexes.
    pub fn titles(page: &str) -> Vec<String> {
        page.split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect()
    }

    /// How many DECISIONS entries have this title: a line that starts `- **` or `- **[`, then the title (quotes dropped), then no
    /// letter or digit. A `(Retired …)` heading starts with other words, so it counts as none.
    pub fn headings(decisions: &str, title: &str) -> usize {
        decisions
            .lines()
            .filter_map(|line| line.strip_prefix("- **"))
            .map(|rest| rest.strip_prefix('[').unwrap_or(rest)) // the index links each title: `- **[title](decisions/name.md)**`
            .filter(|rest| {
                let plain = rest.replace('"', "");
                plain
                    .strip_prefix(title)
                    .is_some_and(|after| !after.chars().next().is_some_and(char::is_alphanumeric))
            })
            .count()
    }

    /// True when a first reader's text names the look page, by its path from the tools' folder.
    pub fn names_the_page(text: &str, page: &str) -> bool {
        text.contains(page)
    }

    /// The text up to the next double quote, its `${…}` pieces dropped (a piece may hold quotes of its own).
    fn quoted(text: &str) -> String {
        let mut kept = String::new();
        let mut depth = 0;
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '$' if chars.peek() == Some(&'{') => {
                    chars.next();
                    depth += 1;
                }
                '{' if depth > 0 => depth += 1,
                '}' if depth > 0 => depth -= 1,
                '"' if depth == 0 => break,
                _ if depth == 0 => kept.push(c),
                _ => {}
            }
        }
        kept.trim().to_string()
    }

    /// The classes of each button that holds `needle`: the `class="…"` of the last `<button` before it. A class the
    /// source passes in as an argument is read after each `class_from` instead. `moved` when the needle is gone.
    pub fn classes(source: &str, needle: &str, class_from: Option<&str>) -> Vec<String> {
        let mut found = Vec::new();
        for (at, _) in source.match_indices(needle) {
            let Some(button) = source[..at].rfind("<button") else {
                continue;
            };
            let class = source[button..]
                .split_once("class=\"")
                .map(|(_, rest)| quoted(rest))
                .unwrap_or_default();
            match class_from {
                Some(call) if class.is_empty() => {
                    found.extend(
                        source
                            .match_indices(call)
                            .map(|(i, _)| quoted(&source[i + call.len()..])),
                    );
                }
                _ => found.push(class),
            }
        }
        if found.is_empty() {
            found.push("moved".to_string());
        }
        found
    }

    /// The label of each button that holds `needle`: the text between the last `>` and the next `</button>`. A label
    /// the source passes in as an argument (`${…}`) is read after each `call` instead: its second quoted text.
    pub fn label(source: &str, needle: &str, call: Option<&str>) -> Vec<String> {
        let mut found = Vec::new();
        for (at, _) in source.match_indices(needle) {
            let Some(end) = source[at..].find("</button>").map(|n| at + n) else {
                continue;
            };
            let start = source[..end].rfind('>').map_or(0, |gt| gt + 1);
            let drawn = source[start..end].trim();
            match call {
                Some(call) if drawn.starts_with("${") => found.extend(passed_labels(source, call)),
                _ => found.push(drawn.to_string()),
            }
        }
        found
    }

    /// The label each `call` passes: the quoted text right after its class, as in `resume(pr, "linkbtn", "Go first")`.
    fn passed_labels(source: &str, call: &str) -> Vec<String> {
        source
            .match_indices(call)
            .filter_map(|(at, _)| {
                let (_class, rest) = source[at + call.len()..].split_once('"')?;
                Some(quoted(rest.strip_prefix(", \"")?))
            })
            .collect()
    }

    /// True when a bar's labels hold both Stop and Resume: they share one slot.
    pub fn stop_beside_resume(labels: &[String]) -> bool {
        let holds = |word: &str| labels.iter().any(|label| label.contains(word));
        holds("Stop") && holds("Resume")
    }

    /// What breaks the look by weight in one view's bar: a button is a blue word, red, the Stages box or the one
    /// filled box.
    pub fn bar_faults(view: &str, classes: &[String]) -> Vec<String> {
        let mut faults = Vec::new();
        let mut filled = 0;
        for class in classes {
            let has = |word: &str| class.split_whitespace().any(|c| c == word);
            if class == "moved" {
                faults.push(format!(
                    "{view}: its source moved: point the row at its new file"
                ));
            } else if !["linkbtn", "danger", "stages", "primary"]
                .into_iter()
                .any(has)
            {
                faults.push(format!("{view}: a plain box (class \"{class}\")"));
            }
            if has("primary") {
                filled += 1;
                if filled == 2 {
                    faults.push(format!("{view}: a second filled box"));
                }
            }
        }
        faults
    }

    /// The top-level `{…}` objects of a list literal, read from just after its `[` up to its matching `]`.
    fn objects(list: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut depth = 0;
        let mut start = 0;
        for (i, c) in list.char_indices() {
            match c {
                '{' | '(' | '[' => {
                    if depth == 0 && c == '{' {
                        start = i;
                    }
                    depth += 1;
                }
                ']' if depth == 0 => break,
                '}' | ')' | ']' => {
                    depth -= 1;
                    if depth == 0 && c == '}' {
                        found.push(&list[start..=i]);
                    }
                }
                _ => {}
            }
        }
        found
    }

    /// What breaks a dialog's foot in one file: the main button (primary, else the red one) is the last, at the right.
    pub fn foot_faults(name: &str, source: &str) -> Vec<String> {
        let mut faults = Vec::new();
        for opener in ["buttons: [", "buttons = ["] {
            for (at, _) in source.match_indices(opener) {
                let list = objects(&source[at + opener.len()..]);
                let last = list.len().saturating_sub(1);
                let early = |mark: &str| list.iter().take(last).any(|o| o.contains(mark));
                let primary = list.iter().any(|o| o.contains("primary: true"));
                if early("primary: true") || (!primary && early("danger: true")) {
                    let line = source[..at].matches('\n').count() + 1;
                    faults.push(format!(
                        "{name}:{line}: a dialog's main button is not the last"
                    ));
                }
            }
        }
        faults
    }

    /// What a closed My PRs row holds beyond the row itself (its caret) and its two links, the PR's number and the
    /// fact's: a folded row carries no action.
    pub fn row_faults(template: &str) -> Vec<String> {
        let row = template.find("<div class=\"top\">").and_then(|start| {
            let time = start + template[start..].find("<div class=\"ptime\">")?;
            let end = template[time..]
                .find('\n')
                .map_or(template.len(), |n| time + n);
            Some(&template[start..end])
        });
        let Some(row) = row else {
            return vec!["the closed row moved: point row_faults at it".to_string()];
        };
        let tags = |open: &str| -> Vec<&str> {
            row.match_indices(open)
                .map(|(at, _)| row[at..].split('>').next().unwrap_or_default())
                .collect()
        };
        let mut faults = Vec::new();
        for (i, tag) in tags("<button").into_iter().enumerate() {
            if i > 0 || !tag.starts_with("<button class=\"caret\"") {
                faults.push(format!("a button on the closed row: {tag}>"));
            }
        }
        for open in ["<input", "<select"] {
            faults.extend(
                tags(open)
                    .into_iter()
                    .map(|tag| format!("a control on the closed row: {tag}>")),
            );
        }
        for tag in tags("<a ") {
            if !tag.contains("class=\"pnum\"") && !tag.contains("href=\"{{ card.fact.link }}\"") {
                faults.push(format!("a link on the closed row: {tag}>"));
            }
        }
        faults
    }
}

mod rawlooks {
    //! The CSS reading behind `pages.rs`'s block `page_rules` look guards (DECISIONS, "Sizes, colours and spacing come only from shared
    //! tokens"). It was the old `tests/rawlooks.py`. Each function reads a text and counts or names what it writes raw:
    //! sizes, colours, corners, tints, spacing, a row's state look, a button's look, a cut box.
    //! The `regex` crate has no look-behind: "not after a word or a dash" is written `(?:^|[^-\w])`.
    use regex::Regex;
    use std::sync::LazyLock;

    /// A regex built once, on first use.
    macro_rules! re {
        ($name:ident, $pattern:expr) => {
            static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).unwrap());
        };
    }

    re!(COMMENT, r"(?s)/\*.*?\*/");
    re!(RULE, r"([^{}]+)\{([^{}]*)\}");
    re!(STYLE, r"(?s)<style>(.*?)</style>");
    re!(
        SIZE,
        r#"(?i)(?:^|\W)(?:--[\w-]*size|font-size)\s*[:=]\s*["']?\s*\.?\d[\d.]*(?:px|em|rem|pt)?\b|(?:^|[^-\w])font\s*:[^;{}"`]*?\.?\d[\d.]*(?:px|em|rem|pt)\b|\bfontSize\s*:\s*\d"#
    );
    re!(
        TEXT,
        r"(?i)(?:^|[^-\w])color\s*:\s*(?:#[0-9a-f]{3,8}\b|(?:rgba?|hsla?)\(|(?:white|black|red|green|blue|gr[ae]y|orange|yellow|purple|pink|silver|navy|teal|cyan|magenta)\b)"
    );
    re!(SIZE_TOKEN, r"(--size-[a-z]+)\s*:");
    re!(COLOUR, r"#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?)\(");
    re!(
        RADIUS,
        r#"(?:^|[^-\w])border(?:-[a-z]+)*-radius\s*:\s*([^;}"'`]+)|\bborderRadius\s*[:=]\s*["'`]([^"'`]+)"#
    );
    re!(CORNER_PART, r"var\([^)]*\)|\S+");
    re!(
        ROW_CLASS,
        r"\.(?:minecard|onerow|tkrow|s2|item|card|revcard|row|mrow|tgcard|tgone|top)(?:$|[^\w-])"
    );
    re!(
        ROW_STATE,
        r"[:.](?:hover|hovered|lit|chosen|onround|open|opened)(?:$|[^\w-])"
    );
    re!(
        LOOK,
        r"(?:^|[^-\w])(?:background(?:-color|-image)?|box-shadow|border-radius)\s*:"
    );
    re!(BUTTON, r"^button(?:$|[^\w-])|\.[\w-]*btn(?:$|[^\w-])");
    re!(
        BUTTON_LOOK,
        r"(?:^|[^-\w])(?:color|background(?:-[a-z]+)*|border(?:-[a-z]+)*|padding(?:-[a-z]+)*|height|min-height)\s*:"
    );
    re!(
        SPACING,
        r#"(?:^|[^-\w])((?:padding|margin)(?:-[a-z]+)*|(?:row-|column-)?gap)\s*:\s*([^;}"'`]+)"#
    );
    re!(
        RAW_PX,
        r"(?:^|[^\w.-])(?:0*[1-9]\d*(?:\.\d+)?px|0*\.\d*[1-9]\d*px)"
    );
    re!(
        CUT,
        r"(?:^|[^-\w])(?:max-height|overflow|(?:-webkit-)?mask(?:-[a-z]+)*)\s*:"
    );
    re!(WRAPPER, r":(?:is|where|has)\(");
    re!(COMMA, r",\s*");
    re!(BETWEEN, r"[\s>+~]+");

    const KEPT_CORNERS: [&str; 7] = ["0", "0px", "50%", "999px", "inherit", "initial", "unset"];

    /// `text` without its `/* … */` comments.
    pub fn strip(text: &str) -> String {
        COMMENT.replace_all(text, "").into_owned()
    }

    /// The `<style>…</style>` bodies of a page, joined.
    pub fn style_of(html: &str) -> String {
        let bodies: Vec<&str> = STYLE
            .captures_iter(html)
            .map(|found| found.get(1).unwrap().as_str())
            .collect();
        bodies.join("\n")
    }

    /// (selectors, body) of each innermost rule of `css`, the comments left out.
    fn rules(css: &str) -> Vec<(String, String)> {
        RULE.captures_iter(&strip(css))
            .map(|rule| (rule[1].to_string(), rule[2].to_string()))
            .collect()
    }

    /// What `raw` finds in `text`, each without the character before it that the regex took.
    fn written(raw: &Regex, text: &str) -> Vec<String> {
        let before = |c: char| !c.is_alphanumeric() && c != '-' && c != '_';
        raw.find_iter(text)
            .map(|found| found.as_str().trim_start_matches(before).to_string())
            .collect()
    }

    /// The raw font sizes `text` writes: `font-size`, `font:` with a size, `fontSize:`, a `--…size:` number.
    pub fn sizes(text: &str) -> Vec<String> {
        written(&SIZE, text)
    }

    /// The raw text colours `text` writes: `color:` with a hex, `rgb(`, `hsl(` or a named colour.
    pub fn text_colours(text: &str) -> Vec<String> {
        written(&TEXT, text)
    }

    /// What is wrong with the `--size-…` tokens of `tokens` (the text of tokens.css): one defined twice, one that
    /// `page` (the page's own files, joined) never uses, or none at all.
    pub fn size_token_faults(tokens: &str, page: &str) -> Vec<String> {
        let names: Vec<&str> = SIZE_TOKEN
            .captures_iter(tokens)
            .map(|found| found.get(1).unwrap().as_str())
            .collect();
        let mut faults = Vec::new();
        if names.is_empty() {
            faults.push("tokens.css names no --size- token".to_string());
        }
        for (at, name) in names.iter().enumerate() {
            if names[..at].contains(name) {
                faults.push(format!("{name} is defined twice: once only"));
            } else if !page.contains(name) {
                faults.push(format!(
                    "{name} is used nowhere in the page: use it or drop it"
                ));
            }
        }
        faults
    }

    /// How many colour values the rules of `css` write, a theme's own rules (`:root[data-theme=…]`) left out.
    pub fn colours(css: &str) -> usize {
        rules(css)
            .iter()
            .filter(|(selectors, _)| {
                !selectors
                    .split(',')
                    .all(|name| name.trim().starts_with(":root[data-theme"))
            })
            .map(|(_, body)| COLOUR.find_iter(body).count())
            .sum()
    }

    /// How many border-radius values `text` writes that are not 0, round or only tokens (`var(--…)`).
    pub fn corners(text: &str) -> usize {
        RADIUS
            .captures_iter(&strip(text))
            .filter(|found| {
                let value = found.get(1).or(found.get(2)).unwrap().as_str();
                let value = value.replace("!important", "");
                CORNER_PART.find_iter(value.trim()).any(|part| {
                    !KEPT_CORNERS.contains(&part.as_str()) && !part.as_str().starts_with("var(")
                })
            })
            .count()
    }

    /// How many colour mixes `text` writes.
    pub fn tints(text: &str) -> usize {
        strip(text).matches("color-mix(").count()
    }

    /// Where the bracket opened at `open` closes in `text`, if it does.
    fn closing(text: &str, open: usize) -> Option<usize> {
        let mut depth = 0;
        for (at, byte) in text.bytes().enumerate().skip(open) {
            match byte {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return Some(at);
            }
        }
        None
    }

    /// `selector` with every `opener…)` group (balanced) cut out.
    pub fn without(selector: &str, opener: &str) -> String {
        let mut selector = selector.to_string();
        while let Some(start) = selector.find(opener) {
            let end =
                closing(&selector, start + opener.len() - 1).map_or(selector.len(), |end| end + 1);
            selector.replace_range(start..end, "");
        }
        selector
    }

    /// `selector` with `:is(`, `:where(` and `:has(` opened up: their insides stay, joined without their commas, so a
    /// state inside a list stays beside the row class it is on.
    pub fn flat(selector: &str) -> String {
        let mut selector = selector.to_string();
        while let Some(wrapper) = WRAPPER.find(&selector) {
            let (start, inside) = (wrapper.start(), wrapper.end());
            let end = closing(&selector, inside - 1).unwrap_or(selector.len());
            let opened = COMMA.replace_all(&selector[inside..end], "").into_owned();
            selector.replace_range(start..(end + 1).min(selector.len()), &opened);
        }
        selector
    }

    /// Each class that a selector of `css` names alone (`.name`, nothing before or after it): `.a:hover`, `.b .a` and
    /// `.a.b` do not count.
    pub fn bare_classes(css: &str) -> std::collections::BTreeSet<String> {
        let mut found = std::collections::BTreeSet::new();
        for (selectors, _) in rules(css) {
            for selector in split(&selectors) {
                let selector = selector.trim();
                let name = selector.strip_prefix('.');
                if let Some(name) = name.filter(|n| {
                    !n.is_empty()
                        && n.chars()
                            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
                }) {
                    found.insert(name.to_string());
                }
            }
        }
        found
    }

    /// The selectors of a list, cut at the commas that are not inside brackets.
    pub fn split(selectors: &str) -> Vec<String> {
        let (mut pieces, mut depth, mut start) = (Vec::new(), 0, 0);
        for (at, byte) in selectors.bytes().enumerate() {
            match byte {
                b'(' => depth += 1,
                b')' => depth -= 1,
                b',' if depth == 0 => {
                    pieces.push(selectors[start..at].to_string());
                    start = at + 1;
                }
                _ => {}
            }
        }
        pieces.push(selectors[start..].to_string());
        pieces
    }

    /// Each selector of the rules of `css` whose body `look` finds, the `:not(…)` parts cut and the wrappers opened up,
    /// that `named` accepts by its compounds (the parts between spaces and `>`, `+`, `~`).
    fn selectors_with(css: &str, look: &Regex, named: impl Fn(&[&str]) -> bool) -> Vec<String> {
        let mut found = Vec::new();
        for (selectors, body) in rules(css) {
            if !look.is_match(&body) {
                continue;
            }
            for piece in split(&without(&selectors, ":not(")) {
                let piece = flat(&piece).trim().to_string();
                let compounds: Vec<&str> = BETWEEN
                    .split(&piece)
                    .filter(|part| !part.is_empty())
                    .collect();
                if named(&compounds) {
                    found.push(piece.clone());
                }
            }
        }
        found
    }

    /// Each rule of `css` that sets a background, shadow or corner for a row class in a state (`:hover`, `.lit`,
    /// `.chosen`, `.onround`, `.open` …), by its selector. Only `ui/rowstate/` may.
    pub fn row_states(css: &str) -> Vec<String> {
        selectors_with(css, &LOOK, |compounds| {
            compounds
                .iter()
                .any(|part| ROW_CLASS.is_match(part) && ROW_STATE.is_match(part))
        })
    }

    /// Each rule of `css` whose last compound names a button (`button`, `.linkbtn`, a class ending in btn) and that sets
    /// its colour, background, border, padding or height, by its selector. Only `ui/button/` may.
    pub fn buttons(css: &str) -> Vec<String> {
        selectors_with(css, &BUTTON_LOOK, |compounds| {
            compounds.last().is_some_and(|last| BUTTON.is_match(last))
        })
    }

    /// Each rule of `css` that sets a max-height, overflow or mask and whose selector lacks `[data-fold]`: only a box
    /// foldUi.box makes may be cut, never a control that happens to carry the class `fold`.
    pub fn cuts(css: &str) -> Vec<String> {
        rules(css)
            .iter()
            .filter(|(_, body)| CUT.is_match(body))
            .flat_map(|(selectors, _)| split(selectors))
            .filter(|piece| !piece.contains("[data-fold]"))
            .map(|piece| piece.trim().to_string())
            .collect()
    }

    /// Each padding, margin or gap (and its -top, -inline, row-gap … forms) of `css` that writes a raw px value other
    /// than 0, as `name: value`.
    pub fn spaces(css: &str) -> Vec<String> {
        SPACING
            .captures_iter(&strip(css))
            .filter(|found| RAW_PX.is_match(&found[2]))
            .map(|found| {
                let value: Vec<&str> = found[2].split_whitespace().collect();
                format!("{}: {}", &found[1], value.join(" "))
            })
            .collect()
    }

    /// Whether `css`, its comments left out, is one `@layer <layer> { … }` block.
    pub fn layered(css: &str, layer: &str) -> bool {
        let text = strip(css);
        let text = text.trim();
        text.starts_with(&format!("@layer {layer} {{")) && text.ends_with('}')
    }

    // The planted tests: each holds a real past break and the allowed forms beside it.

    #[test]
    fn a_planted_raw_size_and_text_colour_are_found() {
        // fc2781abe: the ticket card's 18 and 15.5 px, and a white of its own.
        let planted = ".dialog .head h2 { font-size: 18px; margin: 0; } h2 { font-size: 15.5px } \
                   header .version .auto { color: #ffffff; } .ok { font-size: var(--size-small); color: var(--muted); \
                   background-color: #fff }";
        assert_eq!(sizes(planted), ["font-size: 18px", "font-size: 15.5px"]);
        assert_eq!(text_colours(planted), ["color: #ffffff"]);
        assert_eq!(
            sizes("body { font: 14px/1.4 var(--font-text) } term = { fontSize: 13 }").len(),
            2
        );
        assert_eq!(
            text_colours(".a { color: Red } .b { color: rgb(1, 2, 3) }").len(),
            2
        );
    }

    #[test]
    fn a_planted_raw_corner_and_tint_are_counted() {
        // e81b58089: a list's own 8 px corner and its own lit tint.
        assert_eq!(
            corners("#actList .item { padding: 9px 4px; border-radius: 8px; }"),
            1
        );
        assert_eq!(
            tints(".card.lit { background: color-mix(in srgb, var(--blue) 6%, var(--panel)); }"),
            1
        );
        let allowed = ".a { border-radius: 6px } .b { border-radius: var(--radius-m) } .c { border-radius: 50% } \
                   .d { border-radius: 0 0 var(--x) var(--x) }";
        assert_eq!(corners(allowed), 1);
        assert_eq!(
            tints(".a { background: color-mix(in srgb, var(--blue) 8%, var(--panel)) }"),
            1
        );
        assert_eq!(
            corners(".a { border-top-left-radius: 7px } .b { border-radius: 0px }"),
            1
        );
        assert_eq!(
            corners("box.style.borderRadius = '5px'; /* border-radius: 3px */"),
            1
        );
    }

    #[test]
    fn a_planted_row_hover_is_named() {
        // e81b58089: two lists' own hover backgrounds.
        let past = "a.item:hover { background: var(--grey-bg); } .tkrow:not(.open):hover { background: var(--wash); }";
        assert_eq!(row_states(past), ["a.item:hover", ".tkrow:hover"]);
        let planted =
            ".tkrow:hover { background: var(--tint-hover) } .tkey:hover { color: var(--text) } \
                   .minecard:not(.open, .lit) > .top { padding: 4px }";
        assert_eq!(row_states(planted), [".tkrow:hover"]);
        let wrapped =
        ".tkrow:is(.x, :hover), .tkrow:where(:focus-visible, :hover), .s2.open { background: red }";
        assert_eq!(
            row_states(wrapped),
            [".tkrow.x:hover", ".tkrow:focus-visible:hover", ".s2.open"]
        );
    }

    #[test]
    fn a_planted_button_look_is_named() {
        // c206cc8f4: a card's own small button padding, and Move's outline.
        let past = ".tkact button.small { padding: 2px 12px; } .s2act button.small { border: 1px solid var(--line); }";
        assert_eq!(
            buttons(past),
            [".tkact button.small", ".s2act button.small"]
        );
        let planted = ".x button.small { padding: 2px } .y button { margin: 0 } .z .linkbtn:hover { color: var(--blue) } \
                   .w .cht-btn { height: 3px }";
        assert_eq!(
            buttons(planted),
            [".x button.small", ".z .linkbtn:hover", ".w .cht-btn"]
        );
    }

    #[test]
    fn a_planted_raw_spacing_is_named() {
        let planted = ".a { margin: 7px } .b { padding: 0 var(--space-m) } .c { gap: 0; margin-top: 0px } \
                   .d { padding-inline: 2px 4px; row-gap: 1px } .e { max-width: 9px; margin: auto } /* margin: 5px */";
        assert_eq!(
            spaces(planted),
            ["margin: 7px", "padding-inline: 2px 4px", "row-gap: 1px"]
        );
    }

    #[test]
    fn a_planted_fold_cut_is_named() {
        let planted = ".fold { mask-image: linear-gradient(black, transparent) } \
                   [data-fold].fold { max-height: 9em; overflow: hidden }";
        assert_eq!(cuts(planted), [".fold"]);
    }

    #[test]
    fn a_planted_colour_token_and_layer_break_are_found() {
        let tokens =
            ":root { --size-body: 14px; --size-small: 12px; --size-body: 15px; --size-lost: 9px }";
        let page = "h1 { font-size: var(--size-body) } .hint { font-size: var(--size-small) }";
        assert_eq!(
            size_token_faults(tokens, page),
            [
                "--size-body is defined twice: once only",
                "--size-lost is used nowhere in the page: use it or drop it"
            ]
        );
        assert_eq!(
            size_token_faults(":root { --size-body: 14px }", page),
            [""; 0]
        );
        assert_eq!(size_token_faults(":root { --pad: 4px }", page).len(), 1);
        assert_eq!(
            flat(".a:is(.b, .é"),
            ".a.b.é",
            "a bracket left open, by a letter of two bytes"
        );
        assert_eq!(without(".a:not(.é", ":not("), ".a");
        let common = "h1 { color: var(--title) } :root[data-theme=\"x\"] { --panel: #123456 }";
        assert_eq!(colours(common), 0);
        assert_eq!(
            colours(&format!(
                "{common} .new {{ outline-color: #abc }} /* #def */"
            )),
            1
        );
        assert!(layered(
            "/* a part */\n@layer components {\n  .a { margin: 0 }\n}\n",
            "components"
        ));
        assert!(!layered(".a { margin: 0 }", "components"));
        assert!(!layered("@layer components { .a { margin: 0 } }", "base"));
        assert_eq!(style_of("<style>a</style><p></p><style>b</style>"), "a\nb");
    }
}

mod controls {
    //! The controls list (the switch, part 1): `dev/specs/controls-list.md` has a line for every address and every action
    //! word the page sends, each line names a test that exists, and `prw serve` answers each one. The controls the switch
    //! built (`hours`, `thread-autopush`, `conflict-solve` and the two words that went with the LaunchAgent) work. `prw`
    //! runs as a program in the testkit's sandbox; the test reads `dashboard/` and the list as files.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    use common::ghworld::{answer, mine, open_prs, open_prs_with};
    use common::gitworld::{remote, BRANCH};
    use common::server::Server;
    use common::{World, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    /// What prw serve says for an address it does not have (`routes::not_yet`).
    const NOT_YET: &str = "not built into this prw yet";

    /// The switches: the page sends each stem with `-on` or `-off` (ui/mineswitches, ui/mineflow, the header and Repos).
    const SWITCHES: [&str; 11] = [
        "notify",
        "auto-review",
        "repo-auto-review",
        "auto-rebase",
        "mine-review",
        "auto-fix",
        "auto-push",
        "auto-merge",
        "ticket-plan",
        "ticket-build",
        "ticket-full",
    ];

    /// Words the page sends from a variable (`{action}`), so no call names them.
    const VARIABLE: [&str; 2] = ["reveal-logs", "support-bundle"];

    /// Words that are a chat message's own button, drawn and handled by the page: they send nothing to `/api/action`.
    const PAGE_ONLY: [&str; 2] = ["send-again", "start-and-send"];

    /// An address the page ends with a word it adds (`PATH + "/draft"`): the list names the whole addresses.
    const PREFIXED: [&str; 1] = ["/api/newticket"];

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every file of the page that can send: its scripts and its html, but not the vendored libraries.
    fn page_files() -> Vec<PathBuf> {
        fn walk(folder: &Path, into: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(folder)
                .expect("a folder of the page")
                .flatten()
            {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                if path.is_dir() {
                    if !["vendor", "fonts", "img"].contains(&name.as_str()) {
                        walk(&path, into);
                    }
                } else if name.ends_with(".js") || name.ends_with(".html") {
                    into.push(path);
                }
            }
        }
        let mut files = Vec::new();
        walk(&repo().join("dashboard"), &mut files);
        files.sort();
        files
    }

    /// The characters of `text` from `from` on while `keep` says so.
    fn word_at(text: &str, from: usize, keep: impl Fn(char) -> bool) -> String {
        text[from..].chars().take_while(|c| keep(*c)).collect()
    }

    /// The addresses (`/api/...` in quotes; one the page ends with a key keeps its `/`) and the action words the page
    /// sends, read from `dashboard/` as it is.
    fn sent() -> (BTreeSet<String>, BTreeSet<String>) {
        let (mut addresses, mut words) = (BTreeSet::new(), BTreeSet::new());
        let mut everything = String::new();
        for file in page_files() {
            let text = fs::read_to_string(&file).expect("a page file");
            let mut at = 0;
            while let Some(found) = text[at..].find("/api/") {
                let start = at + found;
                at = start + 5;
                let quoted = text[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| "\"'`".contains(c));
                let address = word_at(&text, start, |c| {
                    c.is_ascii_alphanumeric() || "/_-.".contains(c)
                });
                if quoted && address != "/api/" {
                    addresses.insert(address);
                }
            }
            for opener in ["act(\"", "act('", "{action: \"", "{action:\""] {
                let mut at = 0;
                while let Some(found) = text[at..].find(opener) {
                    let start = at + found + opener.len();
                    let own = !text[..at + found]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                    at = start;
                    let word = word_at(&text, start, |c| c.is_ascii_lowercase() || c == '-');
                    if own && !word.is_empty() {
                        words.insert(word);
                    }
                }
            }
            everything.push_str(&text);
        }
        for word in VARIABLE {
            assert!(everything.contains(word), "the page no longer sends {word}");
            words.insert(word.to_string());
        }
        for stem in SWITCHES {
            assert!(everything.contains(stem), "the page no longer names {stem}");
            words.insert(format!("{stem}-on"));
            words.insert(format!("{stem}-off"));
        }
        for word in PAGE_ONLY {
            words.remove(word);
        }
        (addresses, words)
    }

    /// The list file, its text.
    fn list() -> String {
        fs::read_to_string(repo().join("dev/specs/controls-list.md"))
            .expect("dev/specs/controls-list.md")
    }

    /// The text of one `## <name>` section of the list.
    fn section(text: &str, name: &str) -> String {
        let from = text
            .find(&format!("\n## {name}"))
            .unwrap_or_else(|| panic!("the list has no section {name}"));
        let rest = &text[from + 1..];
        let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
        rest[..end].to_string()
    }

    /// What the lines of a section send: the backticked `GET /api/x`, `POST /api/x` and `POST /api/action word`.
    fn tokens(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
        let (mut addresses, mut words) = (BTreeSet::new(), BTreeSet::new());
        for part in text.split('`').skip(1).step_by(2) {
            let Some((method, rest)) = part.split_once(' ') else {
                continue;
            };
            if !["GET", "POST"].contains(&method) || !rest.starts_with("/api/") {
                continue;
            }
            match rest.strip_prefix("/api/action ") {
                Some(word) => words.insert(word.trim().to_string()),
                None => addresses.insert(rest.trim().to_string()),
            };
        }
        (addresses, words)
    }

    #[test]
    fn the_list_has_a_line_for_every_control_the_page_sends() {
        let (addresses, words) = sent();
        let text = list();
        for name in ["Cards", "Replaced", "Missing", "Built"] {
            section(&text, name);
        }
        let (listed, said) = tokens(&text);
        let replaced = section(&text, "Replaced");
        let mut lacking = Vec::new();
        for address in &addresses {
            let prefix = address.ends_with('/') || PREFIXED.contains(&address.as_str());
            let listed_it = listed.contains(address)
                || (prefix && listed.iter().any(|one| one.starts_with(address.as_str())))
                || replaced.contains(address.as_str());
            if address != "/api/action" && !listed_it {
                lacking.push(address.clone());
            }
        }
        for word in &words {
            if !said.contains(word) {
                lacking.push(format!("action {word}"));
            }
        }
        assert!(lacking.is_empty(), "no line in the list for: {lacking:#?}");
    }

    #[test]
    fn nothing_the_page_needs_is_missing() {
        let missing: Vec<String> = section(&list(), "Missing")
            .lines()
            .filter(|line| line.starts_with("- "))
            .map(String::from)
            .collect();
        assert!(
            missing.is_empty(),
            "the switch does not ship while Missing holds a line: {missing:#?}"
        );
    }

    /// Whether a family file of `tests` holds `mod <name> {` (a merged test file keeps its old name as a block)
    fn is_a_block(tests: &Path, name: &str) -> bool {
        let block = format!("mod {name} {{");
        fs::read_dir(tests).is_ok_and(|dir| {
            dir.filter_map(Result::ok)
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "rs"))
                .any(|entry| {
                    fs::read_to_string(entry.path()).is_ok_and(|text| text.contains(&block))
                })
        })
    }

    #[test]
    fn each_line_names_a_test_that_exists() {
        let text = list();
        let tests = repo().join("crates/prw/tests/testsuite");
        let mut lines = 0;
        for line in section(&text, "Cards")
            .lines()
            .chain(section(&text, "Replaced").lines())
        {
            if !line.starts_with("- ") || !line.contains('`') {
                continue;
            }
            lines += 1;
            let name = line
                .split("test: ")
                .nth(1)
                .map(|rest| {
                    rest.split_whitespace()
                        .next()
                        .unwrap_or_default()
                        .trim_end_matches(['.', ','])
                })
                .unwrap_or_default();
            assert!(
                tests.join(format!("{name}.rs")).is_file() || is_a_block(&tests, name),
                "{line}\n  names no test file or `mod` block of crates/prw/tests/testsuite"
            );
        }
        assert!(
            lines > 100,
            "{lines} lines with a request: the list is not there"
        );
    }

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#,
    );
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn prw_serve_answers_every_listed_control() {
        let text = list();
        let (addresses, words) = tokens(&section(&text, "Cards"));
        let (_s, server) = started();
        let not_built =
            |reply: &common::server::Reply| reply.code == 404 && reply.body.contains(NOT_YET);
        let mut lacking = Vec::new();
        for address in &addresses {
            // an address that takes a POST answers a GET with 405: it is there; one it lacks answers 404 with its line
            let reply = server.api("GET", address, &json!({}));
            if not_built(&reply) {
                lacking.push(address.clone());
            }
        }
        for word in words
            .iter()
            .filter(|word| !["shutdown", "power-on"].contains(&word.as_str()))
        {
            let reply = server.api("POST", "/api/action", &json!({"action": word}));
            if not_built(&reply) {
                lacking.push(format!("action {word}"));
            }
        }
        assert!(lacking.is_empty(), "prw serve lacks: {lacking:#?}");
    }

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "solve_conflicts": {"on": false}, "check_interval": 0}"#;

    #[test]
    fn the_controls_built_for_the_switch_work() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "b.txt", "main's version\n");
        open_prs(
            &w.s,
            &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
        );
        let run = w.s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[]);
        let press = |body: Value| server.api("POST", "/api/action", &body);
        let config = || -> Value {
            serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
                .unwrap()
        };
        let card = || server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();

        // Working hours: the times and the switch, a wrong time refused with nothing saved
        let set = press(json!({"action": "hours", "from": "09:00", "to": "17:30", "on": true}));
        assert_eq!(set.code, 200, "{}", set.body);
        assert_eq!(
            config()["working_hours"],
            json!({"on": true, "from": "09:00", "to": "17:30"})
        );
        let off = press(json!({"action": "hours", "from": "09:00", "to": "17:30", "on": false}));
        assert_eq!(off.code, 200, "{}", off.body);
        assert_eq!(config()["working_hours"]["on"], false);
        assert_eq!(config()["working_hours"]["from"], "09:00", "the times stay");
        let wrong = press(json!({"action": "hours", "from": "9 o'clock", "to": "17:30"}));
        assert_eq!(wrong.code, 400, "{}", wrong.body);
        assert_eq!(config()["working_hours"]["from"], "09:00", "nothing saved");

        // Auto-push: the card's own switch, which needs the card's Auto-fix
        let fix_on =
            press(json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": true}));
        assert_eq!(fix_on.code, 200, "{}", fix_on.body);
        let pushed =
            press(json!({"action": "thread-autopush", "repo": "orders", "pr": 167, "on": false}));
        assert_eq!(pushed.code, 200, "{}", pushed.body);
        assert_eq!(card()["fixPush"]["on"], false);
        let fix_off =
            press(json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": false}));
        assert_eq!(fix_off.code, 200, "{}", fix_off.body);
        let refused =
            press(json!({"action": "thread-autopush", "repo": "orders", "pr": 167, "on": true}));
        assert_eq!(refused.json()["ok"], false, "{}", refused.body);
        assert_eq!(card()["fixPush"]["on"], false, "refused: it stays off");
        let nobody =
            press(json!({"action": "thread-autopush", "repo": "orders", "pr": 999, "on": true}));
        assert_eq!(nobody.json()["ok"], false);

        // Solve on a conflict's row: the conflict session starts, once, though the global switch is off
        assert!(w
            .session(session_id(Kind::Conflict, "ORD-5", "orders", "167"))
            .is_none());
        let solve = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 167}));
        assert_eq!(solve.code, 200, "{}", solve.body);
        let session = w
            .session(session_id(Kind::Conflict, "ORD-5", "orders", "167"))
            .expect("the conflict session");
        assert_eq!(session["pr"], "orders#167");
        let again = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 167}));
        assert_eq!(again.code, 200, "{}", again.body);
        assert_eq!(w.sessions().len(), 1, "one conflict session, not two");
        let none = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 999}));
        assert_eq!(none.json()["ok"], false);

        // A copy of the watcher elsewhere and the note of an older pause have no meaning in prw: answered, nothing to do
        for word in ["take-watcher", "pause-note-seen"] {
            let said = press(json!({"action": word}));
            assert_eq!(said.code, 200, "{word}: {}", said.body);
            assert_eq!(said.json()["ok"], true);
        }
    }

    #[test]
    fn a_failing_check_is_a_row_and_its_rerun_runs_the_failed_jobs_once() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
        let run = "https://github.com/acme/orders/actions/runs/777/job/9";
        node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "name": "build", "detailsUrl": run, "completedAt": "2026-10-31T08:00:00Z",
         "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true},
        {"__typename": "StatusContext", "context": "ci/legacy", "targetUrl": "https://ci.example/1",
         "state": "FAILURE", "isRequired": true}]}}}}]});
        open_prs_with(
            &w.s,
            &[(number, node)],
            vec![answer(&["run", "rerun"], &[], String::new())],
        );
        assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
        let server = Server::start(&w.s, &[]);
        let rows = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0]["ci"]["failing"]
            .clone();
        assert_eq!(rows.as_array().map(Vec::len), Some(2), "{rows}");
        assert_eq!(rows[0]["name"], "build");
        assert_eq!(rows[0]["url"], run);
        assert_eq!(rows[0]["run"], "777", "an Actions run has a Re-run");
        assert_eq!(rows[0]["required"], true);
        assert_eq!(rows[1]["name"], "ci/legacy");
        assert_eq!(
            rows[1]["run"],
            Value::Null,
            "a status from elsewhere has none"
        );

        let reruns = |w: &World| {
            w.s.gh_calls()
                .iter()
                .filter(|call| {
                    call.iter().any(|arg| arg == "rerun") && call.iter().any(|arg| arg == "777")
                })
                .count()
        };
        let before = reruns(&w);
        let press = |check: &str| {
            server.api(
                "POST",
                "/api/action",
                &json!({"action": "check-rerun", "repo": "orders", "pr": 167, "check": check}),
            )
        };
        let done = press("build");
        assert_eq!(done.code, 200, "{}", done.body);
        assert_eq!(reruns(&w), before + 1, "{:?}", w.s.gh_calls());
        for other in ["ci/legacy", "nope", ""] {
            let said = press(other);
            assert_eq!(said.code, 400, "{other}: {}", said.body);
            assert_eq!(said.json()["ok"], false);
        }
        assert_eq!(reruns(&w), before + 1, "a refusal runs nothing");
    }
}

mod controls_own {
    //! The controls the list (`dev/specs/controls-list.md`) once covered only by the check that `prw serve` answers them
    //! (the switch, part 7): Wait for someone, the Jira comments of a story, Stop and End chat session, take a link off a
    //! new ticket, the rules' check, Restore built-in presets and the Logs folder. `prw` runs as a program in the
    //! sandbox; each press is made as the page makes it and read back from the page's own addresses. They cover what
    //! the code already did, so none of them could fail first.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::fs;

    use common::chatworld::{chat, get, jira_with_create, open, serve_at, story};
    use common::ghworld::{mine, open_prs};
    use common::gitworld::{remote, BRANCH};
    use common::server::Server;
    use common::ticketworld::{check, post, say, setup, ticket, world_of, T0};
    use common::{wait, World, PRW};
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "check_interval": 0, "auto_merge": {"on": true}}"#;

    #[test]
    fn wait_for_someone_holds_the_pr_and_says_who() {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "clean")]);
        assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
        let server = Server::start(&w.s, &[]);
        let set = |body: Value| server.api("POST", "/api/waits/set", &body);

        let held = set(
            json!({"repo": "orders", "pr": 167, "who": "Lena", "what": "which markets count as void?", "story": true}),
        );
        assert_eq!(held.code, 200, "{}", held.body);
        assert_eq!(held.json()["ok"], true);
        let card = w.s.prw(&["cards", "--json"]).json();
        assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
        assert_eq!(card["cards"][0]["merge"]["text"], "held: waits for Lena");

        // nobody named, or no PR: refused, the mark stays
        for bad in [
            json!({"repo": "orders", "pr": 167}),
            json!({"repo": "orders", "who": "Lena"}),
        ] {
            let refused = set(bad);
            assert_eq!(refused.code, 400, "{}", refused.body);
            assert_eq!(refused.json()["ok"], false);
        }
        let card = w.s.prw(&["cards", "--json"]).json();
        assert_eq!(card["cards"][0]["wait"]["mark"]["who"], "Lena");
    }

    #[test]
    fn a_stories_comments_are_listed_oldest_first_with_their_link() {
        let mut routes = common::jiraworld::base(&[ticket("API-1", "Add the thing")]);
        routes.push((
        "GET /rest/api/3/issue/API-1/comment?startAt=0&maxResults=100&orderBy=-created".into(),
        json!({"total": 2, "comments": [
            {"id": "8", "created": "2026-10-28T10:00:00.000+0000", "author": {"displayName": "Lena"}, "body": "second"},
            {"id": "7", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Bo"}, "body": "first"}]})
        .to_string(),
    ));
        for _ in 0..common::ticketworld::CHECKS {
            routes.extend([
                (
                    common::jiraworld::SEARCH.into(),
                    common::jiraworld::page(&[ticket("API-1", "Add the thing")]),
                ),
                (
                    common::jiraworld::SEARCH.into(),
                    common::jiraworld::page(&[]),
                ),
            ]);
        }
        let jira = common::jiraworld::start(&routes);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = remote(&w.s);
        check(&w, T0);
        let server = Server::start(&w.s, &[]);

        let listed = get(&server, "/api/tickets/comments?key=API-1");
        assert_eq!(listed["ok"], true, "{listed}");
        let rows = listed["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{listed}");
        assert_eq!(
            (rows[0]["who"].as_str(), rows[0]["id"].as_str()),
            (Some("Bo"), Some("7"))
        );
        assert_eq!(rows[1]["who"], "Lena");
        assert!(
            rows[0]["url"]
                .as_str()
                .unwrap()
                .ends_with("/browse/API-1?focusedCommentId=7"),
            "{listed}"
        );
        let bad = server.api("GET", "/api/tickets/comments?key=nope", &json!({}));
        assert_eq!(bad.code, 400, "{}", bad.body);
    }

    #[test]
    fn stop_ends_a_chats_session_and_end_chat_session_ends_the_chat_with_its_thread_kept() {
        let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
        let server = serve_at(&w, "chat", T0);
        let id = open(&server, "New ticket", json!({"about": "a retry flag"}));
        let session = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(session).is_some()), "its own session");

        let stopped = post(&server, "/api/chat/stop", &json!({"id": id}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(stopped["chat"]["state"], "stopped");
        assert_eq!(w.state_of(session), "ended");
        let kept = chat(&server, &id);
        assert!(
            kept["messages"]
                .as_array()
                .unwrap()
                .iter()
                .any(|one| one["text"]
                    .as_str()
                    .is_some_and(|text| text.starts_with("Its session stopped"))),
            "{kept}"
        );

        let closed = post(&server, "/api/chat/close", &json!({"id": id}));
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(closed["chat"]["state"], "ended");
        assert!(!chat(&server, &id)["messages"]
            .as_array()
            .unwrap()
            .is_empty());
        let again = post(&server, "/api/chat/close", &json!({"id": id}));
        assert_eq!(again["ok"], true, "closing twice is fine");

        let nobody = server.api("POST", "/api/chat/stop", &json!({"id": "ffffffff"}));
        assert_eq!(nobody.json()["ok"], false, "{}", nobody.body);
        server.stop();
    }

    #[test]
    fn a_link_on_the_new_ticket_can_be_taken_off() {
        let mine = [story("API-5121", "Add the void flag to orders")];
        let jira = jira_with_create(&mine);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = remote(&w.s);
        check(&w, T0);
        let server = serve_at(&w, "nt", T0);
        let id = open(&server, "New ticket", json!({"about": "retry"}));
        let session = session_id(Kind::Chat, &id, "", "");
        let linked = say(
            &w,
            (session, "nt"),
            &["ticket-draft", &id, "set", "link=blocks API-5121"],
        );
        assert_eq!(linked.code, 0, "{}{}", linked.out, linked.err);
        let links = |server: &Server| {
            get(server, &format!("/api/newticket/draft?chat={id}"))["links"].clone()
        };
        assert_eq!(
            links(&server).as_array().map(Vec::len),
            Some(1),
            "{}",
            links(&server)
        );

        let off = post(
            &server,
            "/api/newticket/unlink",
            &json!({"chat": id, "key": "API-5121"}),
        );
        assert_eq!(off["ok"], true, "{off}");
        assert_eq!(links(&server), json!([]));
        let gone = server.api(
            "POST",
            "/api/newticket/unlink",
            &json!({"chat": id, "key": "API-5121"}),
        );
        assert_eq!(
            gone.json()["ok"],
            false,
            "a link that is not there: {}",
            gone.body
        );
        let odd = server.api(
            "POST",
            "/api/newticket/unlink",
            &json!({"chat": id, "key": "not a key"}),
        );
        assert_eq!(odd.json()["ok"], false, "{}", odd.body);
        server.stop();
    }

    #[test]
    fn the_rules_check_reads_the_form_and_names_a_wrong_rule() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let repos = json!([{"repo": "acme/orders", "name": "orders"}]);

        let fine = server.api(
        "POST",
        "/api/rules/check",
        &json!({"config": {"repos": repos, "rules": [{"repo": "orders", "review_level": "none"}]}}),
    );
        assert_eq!(fine.code, 200, "{}", fine.body);
        assert_eq!(fine.json()["ok"], true);
        assert_eq!(fine.json()["problem"], Value::Null, "{}", fine.body);

        let wrong = server.api(
        "POST",
        "/api/rules/check",
        &json!({"config": {"repos": repos, "rules": [{"repo": "orders", "review_level": "sometimes"}]}}),
    );
        assert_eq!(wrong.code, 200, "{}", wrong.body);
        let problem = &wrong.json()["problem"];
        assert!(
            problem["field"].is_string() && problem["text"].is_string(),
            "{}",
            wrong.body
        );

        let nothing = server.api("POST", "/api/rules/check", &json!({}));
        assert_eq!(nothing.code, 400, "{}", nothing.body);
    }

    #[test]
    fn restore_built_in_presets_brings_back_the_ones_you_hid() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let install = s.root().join("install");
        fs::create_dir_all(install.join("presets")).unwrap();
        fs::create_dir_all(install.join("dashboard")).unwrap();
        fs::write(install.join("dashboard/index.html"), "<html></html>").unwrap();
        fs::write(
        install.join("presets/default-presets.json"),
        json!({"org": "acme", "host": "github.com", "presets": [{"title": "Core", "jira_team": "CORE", "repos": [{"repo": "acme/extra", "name": "extra", "blocker": true, "auto_review": true, "evidence": "the team owns it"}], "check_interval": 120}]}).to_string(),
    )
    .unwrap();
        let dir = install.join("dashboard").to_string_lossy().into_owned();
        let server = Server::start(&s, &[("PRW_PAGE_DIR", &dir)]);
        let titles = || -> Vec<String> {
            get(&server, "/api/presets")["presets"]
                .as_array()
                .unwrap()
                .iter()
                .map(|one| one["title"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(titles(), ["Core"]);

        let hidden = post(&server, "/api/presets/delete", &json!({"title": "Core"}));
        assert_eq!(hidden["ok"], true, "{hidden}");
        assert!(titles().is_empty());
        let back = post(&server, "/api/presets/restore", &json!({}));
        assert_eq!(back["ok"], true, "{back}");
        assert_eq!(titles(), ["Core"]);
        server.stop();
    }

    #[test]
    fn the_logs_folder_opens_through_the_systems_opener() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let log = s.home().join("opened.log");
        let server = Server::start(&s, &[("PRW_OPEN_LOG", log.to_str().unwrap())]);
        let said = post(&server, "/api/action", &json!({"action": "reveal-logs"}));
        assert_eq!(said["ok"], true, "{said}");
        let text = fs::read_to_string(&log).expect("the opener was asked");
        let opened: Value = serde_json::from_str(text.lines().next().unwrap()).unwrap();
        assert_eq!(opened["what"], "open");
        assert_eq!(opened["path"], s.state().join("logs").to_str().unwrap());
        server.stop();
    }
}

pub mod ui_kit {
    //! The parts catalogue (`/ui-kit`, dashboard/ui-kit.html): every part of `dashboard/ui/` and every template part is
    //! in it with its kind, and a control has its five states or a reason. The tests read the files and the served page (the
    //! render test and the box test, which need a browser, are a page test for the tests lane: not in a tools commit).
    use crate::common;

    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::{Path, PathBuf};

    use common::server::Server;
    use common::PRW;
    use regex::Regex;
    use serde_json::json;
    use testkit::Sandbox;

    /// The folders of `dashboard/ui/` that draw no part of their own, the number at the build. The list only shrinks.
    const NO_STATES_MAX: usize = 81;
    /// The classes two part folders style alone, the number at the build. The list only shrinks.
    const SHARED_MAX: usize = 4;
    /// The kinds that are controls: they give the five states, or a reason for each they lack.
    const CONTROL_KINDS: [&str; 4] = ["button", "row", "menu", "fold"];
    const STATES: [&str; 5] = ["normal", "hover", "disabled", "busy", "error"];
    /// Every kind a part may name.
    const KINDS: [&str; 8] = [
        "button", "row", "card", "bar", "dialog", "menu", "fold", "other",
    ];

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The index just after the end of the code (strings, template literals and comments skipped) that starts at `i`,
    /// which ends at the first `)`, `}` or `]` that nothing inside it opened.
    fn code_end(b: &[u8], mut i: usize) -> usize {
        let mut open = 0usize;
        while i < b.len() {
            match b[i] {
                b'(' | b'{' | b'[' => open += 1,
                b')' | b'}' | b']' => {
                    if open == 0 {
                        return i;
                    }
                    open -= 1;
                }
                quote @ (b'"' | b'\'') => {
                    i += 1;
                    while i < b.len() && b[i] != quote {
                        i += if b[i] == b'\\' { 2 } else { 1 };
                    }
                }
                b'`' => {
                    i += 1;
                    while i < b.len() && b[i] != b'`' {
                        if b[i] == b'\\' {
                            i += 1;
                        } else if b[i] == b'$' && b.get(i + 1) == Some(&b'{') {
                            i = code_end(b, i + 2);
                        }
                        i += 1;
                    }
                }
                b'/' if b.get(i + 1) == Some(&b'/') => {
                    while i < b.len() && b[i] != b'\n' {
                        i += 1;
                    }
                }
                b'/' if b.get(i + 1) == Some(&b'*') => {
                    i += 2;
                    while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                        i += 1;
                    }
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        b.len()
    }

    /// Each `part("name", …)` of `text` (a call, not `x.part(`): the name and the call's whole text.
    fn part_calls(text: &str) -> Vec<(String, String)> {
        let found = Regex::new(r#"(?:^|[^.\w])part\("([\w-]+)""#).unwrap();
        found
            .captures_iter(text)
            .map(|caught| {
                let whole = caught.get(0).unwrap();
                let open = whole.start() + whole.as_str().find("part(").unwrap() + "part(".len();
                let end = code_end(text.as_bytes(), open);
                (caught[1].to_string(), text[open..end].to_string())
            })
            .collect()
    }

    /// The kind of a part: the first key of its settings (a fixture's own `kind:` is no part's kind).
    fn kind_of(call: &str) -> Option<String> {
        let kind = Regex::new(r#"^\s*"[\w-]+",\s*\{\s*kind:\s*"(\w+)""#).unwrap();
        kind.captures(call).map(|caught| caught[1].to_string())
    }

    /// The js files of `dashboard/ui/`, by folder.
    fn ui_files() -> BTreeMap<String, Vec<(String, String)>> {
        let mut folders = BTreeMap::new();
        for folder in fs::read_dir(root().join("dashboard/ui")).unwrap().flatten() {
            if !folder.path().is_dir() {
                continue;
            }
            let mut files = Vec::new();
            for file in fs::read_dir(folder.path()).unwrap().flatten() {
                let path = file.path();
                if path.extension().is_some_and(|ext| ext == "js") {
                    files.push((
                        path.file_name().unwrap().to_string_lossy().into_owned(),
                        fs::read_to_string(&path).unwrap(),
                    ));
                }
            }
            folders.insert(folder.file_name().to_string_lossy().into_owned(), files);
        }
        folders
    }

    fn no_states() -> BTreeMap<String, String> {
        let file = root().join("crates/prw/tests/testsuite/ui_kit_no_states.json");
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    #[test]
    fn every_part_folder_gives_states_or_a_reason() {
        let listed = no_states();
        assert!(
            listed.len() <= NO_STATES_MAX,
            "ui_kit_no_states.json has {} folders; it only shrinks ({NO_STATES_MAX})",
            listed.len()
        );
        let mut wrong = Vec::new();
        for (folder, files) in ui_files() {
            let with_states = files.iter().any(|(_, text)| {
                part_calls(text)
                    .iter()
                    .any(|(_, call)| call.contains("states"))
                    || (text.contains("parts.") && text.contains(".states ="))
            });
            let has_part = files.iter().any(|(_, text)| !part_calls(text).is_empty());
            match (listed.get(&folder), with_states, has_part) {
                (None, true, _) | (Some(_), false, false) => {}
                (None, false, _) => wrong.push(format!("{folder}: no states and not on the list")),
                (Some(_), _, true) => {
                    wrong.push(format!("{folder}: has a part, take it off the list"))
                }
                (Some(_), true, false) => {
                    wrong.push(format!("{folder}: gives states, take it off the list"))
                }
            }
        }
        for folder in listed.keys() {
            if !root().join("dashboard/ui").join(folder).is_dir() {
                wrong.push(format!("{folder}: on the list, but not a folder"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The `*.css` files of one folder of `dashboard/ui/`, joined.
    fn folder_css(folder: &str) -> String {
        fs::read_dir(root().join("dashboard/ui").join(folder))
            .unwrap()
            .flatten()
            .filter(|file| file.path().extension().is_some_and(|ext| ext == "css"))
            .map(|file| fs::read_to_string(file.path()).unwrap())
            .collect()
    }

    /// A selector list cut at its commas outside brackets: `:is(.a, .b)` stays whole.
    fn split_top_level(text: &str) -> Vec<&str> {
        let (mut parts, mut depth, mut start) = (Vec::new(), 0i32, 0);
        for (at, ch) in text.char_indices() {
            match ch {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(&text[start..at]);
                    start = at + 1;
                }
                _ => {}
            }
        }
        parts.push(&text[start..]);
        parts
    }

    /// The classes a css text styles alone as a selector (`.x`, `.x:hover`), not inside a longer one (`.a .x`, `.a.x`).
    fn lone_classes(css: &str) -> BTreeSet<String> {
        let comments = Regex::new(r"(?s)/\*.*?\*/").unwrap();
        let css = comments.replace_all(css, "");
        let rules = Regex::new(r"([^{}]*)\{").unwrap();
        let lone = Regex::new(r"^\.([\w-]+)(?::{1,2}[\w-]+(?:\([^)]*\))?)*$").unwrap();
        let mut found = BTreeSet::new();
        for rule in rules.captures_iter(&css) {
            let text = rule[1].trim();
            if text.starts_with('@') {
                continue;
            }
            for selector in split_top_level(text) {
                if let Some(caught) = lone.captures(selector.trim()) {
                    found.insert(format!(".{}", &caught[1]));
                }
            }
        }
        found
    }

    /// The widths each theme is drawn at: a desktop and a phone.
    pub const WIDTHS: [u32; 2] = [1240, 390];

    /// The themes and the widths that show one problem.
    #[derive(Default)]
    pub struct Seen {
        pub themes: BTreeSet<String>,
        pub widths: BTreeSet<u32>,
    }

    /// One line per problem: its themes, and its width when only one of the two shows it.
    pub fn report(found: &BTreeMap<String, Seen>) -> Vec<String> {
        found
            .iter()
            .map(|(problem, seen)| {
                let n = seen.themes.len();
                match seen.widths.iter().collect::<Vec<_>>().as_slice() {
                    [w] if WIDTHS.len() > 1 => format!("{problem} [{n} themes, {w} px]"),
                    _ => format!("{problem} [{n} themes]"),
                }
            })
            .collect()
    }

    #[test]
    fn a_problem_seen_at_one_width_names_its_width() {
        let both = |w: &[u32]| Seen {
            themes: ["x".to_string(), "y".to_string()].into(),
            widths: w.iter().copied().collect(),
        };
        let found = BTreeMap::from([
            ("a".to_string(), both(&[1240, 390])),
            (
                "b".to_string(),
                Seen {
                    themes: ["x".to_string()].into(),
                    widths: [390].into(),
                },
            ),
        ]);
        assert_eq!(report(&found), ["a [2 themes]", "b [1 themes, 390 px]"]);
    }

    fn shared_classes() -> BTreeMap<String, String> {
        let file = root().join("crates/prw/tests/testsuite/css_shared_classes.json");
        serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
    }

    #[test]
    fn no_two_part_folders_style_one_class_alone() {
        let listed = shared_classes();
        assert!(
            listed.len() <= SHARED_MAX,
            "css_shared_classes.json has {} classes; it only shrinks ({SHARED_MAX})",
            listed.len()
        );
        let mut folders_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for folder in ui_files().keys() {
            for class in lone_classes(&folder_css(folder)) {
                folders_of.entry(class).or_default().push(folder.clone());
            }
        }
        let mut wrong = Vec::new();
        for (class, folders) in &folders_of {
            if folders.len() > 1 && !listed.contains_key(class) {
                wrong.push(format!(
                    "{class}: styled alone by {}: put it under its part, or list it with a reason",
                    folders.join(", ")
                ));
            }
        }
        for class in listed.keys() {
            if folders_of.get(class).map_or(0, Vec::len) < 2 {
                wrong.push(format!("{class}: no longer shared, take it off the list"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_part_whose_css_has_a_hover_rule_draws_its_hover() {
        let mut wrong = Vec::new();
        for (folder, files) in ui_files() {
            let css = folder_css(&folder);
            if !css.contains(":hover") {
                continue;
            }
            for (_, text) in files {
                for (name, call) in part_calls(&text) {
                    if call.contains("hover: \"None.") {
                        wrong.push(format!("{name}: its css has a :hover rule, so it has a hover to draw (the .hovered class beside it)"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_tour_draws_only_the_states_the_parts_have() {
        let all: String = ui_files()
            .into_values()
            .flatten()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n");
        // a state is read as `.states["a b"]` or `.states.normal`, and kept as a key: `"a b": ` or `normal: `
        let used = Regex::new(r#"\.states(?:\["([^"]+)"\]|\.(\w+))"#).unwrap();
        let mut wrong = Vec::new();
        for (folder, files) in ui_files() {
            for (file, text) in files {
                for caught in used.captures_iter(&text) {
                    let state = caught.get(1).or_else(|| caught.get(2)).unwrap().as_str();
                    let key = Regex::new(&format!(r#"(?:"{0}"|\b{0}):\s"#, regex::escape(state)))
                        .unwrap();
                    if !key.is_match(&all) {
                        wrong.push(format!(
                            "{folder}/{file}: reads the state \"{state}\", which no part has"
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_control_gives_the_five_states_or_a_reason() {
        let mut wrong = Vec::new();
        let mut count = 0;
        for (folder, files) in ui_files() {
            for (file, text) in files {
                for (name, call) in part_calls(&text) {
                    count += 1;
                    let Some(kind) = kind_of(&call) else {
                        wrong.push(format!("{folder}/{file}: {name} names no kind"));
                        continue;
                    };
                    if !KINDS.contains(&kind.as_str()) {
                        wrong.push(format!("{name}: {kind} is no kind"));
                    }
                    if !(CONTROL_KINDS.contains(&kind.as_str()) || call.contains("control: true")) {
                        continue;
                    }
                    for state in STATES {
                        if !call.contains(&format!("{state}: {{"))
                            && !call.contains(&format!("{state}: \"None."))
                        {
                            wrong.push(format!("{name}: no {state} state and no reason"));
                        }
                    }
                }
            }
        }
        assert!(count > 50, "{count} parts found: the reader is lost");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// The templates that draw no part of the page's own: the page's frame, Settings, the tools of Settings, the first
    /// run, a session's screen and the card's row macros. Each is a whole screen or a piece of one, not a part of the
    /// app's cards.
    fn needs_no_part(template: &str) -> bool {
        let name = template.trim_end_matches(".html");
        [
            "base",
            "claude_how",
            "effective_table",
            "fold_summary",
            "mine_rows",
            "phone_box",
            "presets_editor",
            "result",
            "undo_dialog",
            "yours_editor",
            "session_screen",
        ]
        .contains(&name)
            || name.starts_with("settings")
            || name.starts_with("tool_")
            || name.starts_with("setup")
    }

    #[test]
    fn every_page_template_is_in_the_catalogue() {
        let drawn: Vec<&str> = prw_pages::ui_kit::PARTS
            .iter()
            .map(|(name, _)| *name)
            .collect();
        let mut wrong = Vec::new();
        for entry in fs::read_dir(root().join("crates/features/pages/templates"))
            .unwrap()
            .flatten()
        {
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some(name) = file.strip_suffix(".html") else {
                continue;
            };
            if !drawn.contains(&name) && !needs_no_part(&file) {
                wrong.push(format!(
                    "{file}: not in the catalogue (crates/features/pages/ui-kit/)"
                ));
            }
        }
        for name in &drawn {
            if !root()
                .join("crates/features/pages/templates")
                .join(format!("{name}.html"))
                .is_file()
            {
                wrong.push(format!("{name}: in the catalogue, but no template"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_served_ui_kit_names_each_part_and_its_kind() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"title": "Test"}"#);
        let server = Server::start(&s, &[]);
        let page = server.page("/ui-kit");
        assert_eq!(page.code, 200);
        assert!(!page.body.contains("/*{{"), "a mark is left in the page");
        let served: BTreeMap<String, String> = part_calls(&page.body).into_iter().collect();
        let mut named = Vec::new();
        for (_, files) in ui_files() {
            for (_, text) in files {
                named.extend(part_calls(&text).into_iter().map(|(name, _)| name));
            }
        }
        assert!(named.len() > 50);
        for name in &named {
            let call = served
                .get(name)
                .unwrap_or_else(|| panic!("{name} is not in the served UI kit"));
            assert!(kind_of(call).is_some(), "{name} names no kind");
        }
        assert!(
            page.body.contains(r#""name":"my_prs""#) && page.body.contains(r#""kind":"card""#),
            "the template part my_prs and its kind"
        );
        assert!(
            page.body.contains(r#"class=\"band mine\""#),
            "its template drawn, as the page's script holds it"
        );
        assert!(
            !page.body.contains(r#""error":"template "#),
            "a template part's state draws with an error"
        );

        let none =
            json!({"band": {"count": 0, "counts": [], "cards": [], "writes": false, "stale": []}})
                .to_string();
        let drawn = server.form("/ui-kit/part", &[("name", "my_prs"), ("fixture", &none)]);
        assert_eq!(drawn.code, 200, "{}", drawn.body);
        assert!(
            drawn.body.contains(r#"class="band mine""#),
            "{}",
            drawn.body
        );
        assert_eq!(
            server
                .form("/ui-kit/part", &[("name", "nothing"), ("fixture", &none)])
                .code,
            404
        );
        assert_eq!(
            server
                .form("/ui-kit/part", &[("name", "my_prs"), ("fixture", "{")])
                .code,
            400
        );
    }

    /// A template part is drawn through `Pages::render`, which adds the page's own names (`token`, `theme`, `docs`): a
    /// template that reads one of them draws in every cell, not as an error.
    #[test]
    fn a_template_part_is_drawn_with_the_pages_own_names() {
        let code = fs::read_to_string(root().join("crates/features/pages/src/ui_kit.rs")).unwrap();
        assert!(
            !code.contains("templates.render("),
            "ui_kit.rs draws with Templates::render: use Pages::render"
        );
        assert!(
            code.contains("pages.render("),
            "ui_kit.rs draws no part through Pages::render"
        );
    }
}

mod ui_kit_word {
    use std::fs;
    use std::path::Path;

    /// The gallery was renamed the UI kit: the comments of these parts say "the UI kit", never "gallery"
    /// (`ui/button/buttonstates.js`, `ui/chat/chat.js`, `ui/checkpills/checkpills.js`, `ui/cidot/cidot.js`,
    /// `ui/itemwords/itemwords.js`,
    /// `ui/jiracomment/jiracomment.js`, `ui/merged/merged.js`, `ui/minecard/minecardstates.js`, `ui/parts.js`,
    /// `ui/prrow/prrowstates.js`, `ui/questions/questions.js`, `ui/rowstate/rowstates.js`, `ui/shell/shell.js`,
    /// `ui/startdialog/startdialog.js`, `ui/ticketneeded/ticketneeded.js`, `ui/ticketsubs/ticketsubs.js`).
    #[test]
    fn the_parts_comments_say_ui_kit_not_gallery() {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/ui");
        let files = [
            "button/buttonstates.js",
            "chat/chat.js",
            "checkpills/checkpills.js",
            "cidot/cidot.js",
            "itemwords/itemwords.js",
            "jiracomment/jiracomment.js",
            "merged/merged.js",
            "minecard/minecardstates.js",
            "parts.js",
            "prrow/prrowstates.js",
            "questions/questions.js",
            "rowstate/rowstates.js",
            "shell/shell.js",
            "startdialog/startdialog.js",
            "ticketneeded/ticketneeded.js",
            "ticketsubs/ticketsubs.js",
        ];
        let mut old = Vec::new();
        for file in files {
            let text = fs::read_to_string(ui.join(file)).unwrap();
            for (n, line) in text.lines().enumerate() {
                if let Some((_, comment)) = line.split_once("//") {
                    if comment.to_lowercase().contains("gallery") {
                        old.push(format!("ui/{file}:{}: {}", n + 1, line.trim()));
                    }
                }
            }
        }
        assert!(
            old.is_empty(),
            "comments still say gallery:\n{}",
            old.join("\n")
        );
    }
}
