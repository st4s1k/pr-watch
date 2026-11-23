//! The switch, part 8 end to end: `prw install --switch` run as a program in a temp HOME with the old app's leavings,
//! a fake launchctl and a fake tmux. It boots the LaunchAgent out, ends the old tmux server, puts the release's skills
//! over the old copies (your edits stay), writes the hook and the rules in prw's words, takes in what you set per PR
//! (waits, Auto-fix, Auto-push, your final marks) and not the locks and timers, and records the release that ran it.
//! The first check after it starts no review, a held PR stays held, and a second run changes nothing.
use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::ghworld::{answer, mine, node, open_prs_with};
use common::gitworld::BRANCH;
use common::server::Server;
use common::switchworld::{old_settings, write, Old, LABEL, VERSION};
use common::PRW;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

/// What you set per PR, as the old app kept it, and the files that must not come over.
fn old_state(old: &Old) {
    let state = |name: &str, text: Value| write(&old.state(name), &text.to_string());
    state(
        "waits.json",
        json!({"ORD-5": {"who": "Lena", "what": "which markets count as void?", "link": "", "by": "you",
            "at": "2026-10-20T10:00:00Z"}}),
    );
    state(
        "after.json",
        json!({"orders#168": {"after": "orders#167", "key": "ORD-5", "at": "2026-10-20T10:00:00Z", "since": ""},
            "orders#169": {"after": "web", "key": "ORD-7", "at": "2026-10-20T10:00:00Z", "since": ""}}),
    );
    state("autofix.json", json!({"orders#167": false, "met": true}));
    state(
        "fixpush.json",
        json!({"orders#167": {"stay": true}, "orders#168": {"offered": "abc"}}),
    );
    state(
        "self-review/orders/167.json",
        json!({"repo": "orders", "pr": 167, "head": "h167", "findings": [
            {"id": "f1", "file": "a.txt", "line": 3, "title": "A null case", "problem": "It breaks.", "fix": "Check it.",
                "severity": "minor", "mark": "not relevant", "markBy": "you", "why": "on purpose"},
            {"id": "f2", "title": "A wrong total", "problem": "It adds twice.", "severity": "critical",
                "mark": "done", "markBy": "you"},
            {"id": "f3", "title": "A long name", "problem": "Too long.", "severity": "minor",
                "mark": "left as is", "markBy": "you"},
            {"id": "f4", "title": "Still open", "problem": "Not marked.", "severity": "minor", "mark": ""},
            {"id": "f5", "title": "Fixed locally", "problem": "Not final.", "severity": "minor",
                "mark": "fixed locally", "markBy": "you"},
        ]}),
    );
    state(
        "settle.json",
        json!({"orders#167": {"f6": {"state": "left as is", "by": "you", "round": 1}}}),
    );
    // a lock that lapses, a timer, and the marks of sessions that wait for the Mac: none of them comes over
    state(
        "branchhold.json",
        json!({"orders#167": {"job": "fix-1", "at": "2026-10-20T10:00:00Z"}}),
    );
    state("claimwait.json", json!({"ORD-5": "2026-10-20T10:00:00Z"}));
    write(&old.state("macwait/fix-1"), "waits for the Mac\n");
    write(&old.state("machold/fix-1"), "held\n");
}

fn skills(old: &Old) {
    old.skill(
        "pr-fix",
        &[
            ("SKILL.md", "pr-fix as it was\n"),
            ("config.sh", "#!/bin/sh\n"),
        ],
        &[],
    );
    old.skill(
        "pr-review",
        &[
            ("SKILL.md", "pr-review as it was\n"),
            ("config.sh", "#!/bin/sh\n"),
        ],
        &[("config.sh", "#!/bin/sh\necho yours\n")],
    );
}

/// GitHub's world for the first check: your PR 167, approved and clean, never reviewed by you, and a teammate's PR 170
/// that you reviewed at its head.
fn github(old: &Old) {
    let (_, mut yours) = mine(167, ("h167", BRANCH, "main"), "clean");
    yours["reviews"] = json!({"nodes": [
        {"author": {"login": "ann"}, "state": "APPROVED", "commit": {"oid": "h167"}}]});
    let mut theirs = node(
        170,
        "ann",
        "ORD-9 Their thing",
        json!({"headRefOid": "h170"}),
    );
    theirs["reviews"] = json!({"nodes": [
        {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h170"}}]});
    open_prs_with(
        &old.s,
        &[(167, yours), (170, theirs)],
        vec![answer(&["pr", "merge"], &[], String::new())],
    );
}

/// Every file of the state folder (but its logs and db) and of HOME with its bytes, a link with its target.
fn snapshot(old: &Old) -> BTreeMap<String, String> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if name.starts_with("state/logs") || name.starts_with("state/pr-watch.db") {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if kind.is_symlink() {
                found.insert(
                    name,
                    format!("-> {}", fs::read_link(&path).unwrap().display()),
                );
            } else if kind.is_dir() {
                found.insert(name.clone(), "dir".into());
                walk(root, &path, found);
            } else {
                found.insert(name, fs::read_to_string(&path).unwrap_or_default());
            }
        }
    }
    let mut found = BTreeMap::new();
    for folder in [old.s.state(), old.s.home()] {
        walk(old.s.root(), &folder, &mut found);
    }
    found
}

fn names(old: &Old, sql: &str) -> Vec<String> {
    let db = old.db();
    let mut query = db.prepare(sql).unwrap();
    let rows = query.query_map([], |row| row.get::<_, String>(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

fn merges(old: &Old) -> usize {
    old.s
        .gh_calls()
        .iter()
        .filter(|call| call.join(" ").contains("pr merge"))
        .count()
}

#[test]
fn the_switch_takes_over_from_the_old_app_once() {
    let old = Old::new(CONFIG);
    old.launch_agent();
    old.tmux(&[("review-1", "❯ waiting for you")]);
    skills(&old);
    old.claude_settings(&old_settings());
    old_state(&old);

    let run = old.switch();
    assert_eq!(run.code, 0, "{}", run.err);

    // the old LaunchAgent is booted out and its plist is gone; the old tmux server ended
    let plist = old.home(&format!("Library/LaunchAgents/{LABEL}.plist"));
    assert!(!plist.exists(), "{}", run.out);
    let launched = old.calls("launchctl.log");
    assert_eq!(launched.len(), 1, "{launched:?}");
    assert_eq!(launched[0][0], "bootout");
    assert!(
        launched[0][1].ends_with(&format!("/{LABEL}")),
        "{launched:?}"
    );
    assert!(old
        .calls("tmux.log")
        .iter()
        .any(|call| call.contains(&"kill-server".to_string())));

    // the release's skills over the old copies; the helper you did not edit goes, the one you edited stays
    let copy =
        |skill: &str, file: &str| fs::read_to_string(old.state("skills").join(skill).join(file));
    assert_eq!(
        copy("pr-fix", "SKILL.md").unwrap(),
        "pr-fix in prw's words\n"
    );
    assert!(
        copy("pr-fix", "config.sh").is_err(),
        "an untouched helper goes"
    );
    assert_eq!(
        copy("pr-review", "config.sh").unwrap(),
        "#!/bin/sh\necho yours\n"
    );
    let base = |skill: &str| {
        fs::read_to_string(old.state("skills-base").join(skill).join("SKILL.md")).unwrap()
    };
    assert_eq!(base("pr-fix"), "pr-fix in prw's words\n");
    let link = old.home(".claude/skills/pr-fix");
    assert_eq!(
        fs::read_link(&link).unwrap(),
        old.state("skills").join("pr-fix")
    );

    // Claude's settings: the hook and the rule in prw's words; what is not PR Watch's stays
    let settings = old.settings();
    let prw = fs::canonicalize(PRW)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    for event in ["SessionStart", "UserPromptSubmit"] {
        let commands: Vec<&str> = settings["hooks"][event]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["hooks"].as_array().unwrap())
            .map(|hook| hook["command"].as_str().unwrap())
            .collect();
        let ours: Vec<&&str> = commands
            .iter()
            .filter(|line| line.contains("session-start"))
            .collect();
        assert_eq!(ours.len(), 1, "{event}: {commands:?}");
        assert!(
            ours[0].contains(&prw) && !ours[0].contains(".sh"),
            "{ours:?}"
        );
    }
    assert!(settings["hooks"]["SessionStart"]
        .to_string()
        .contains("echo mine"));
    let allow: Vec<&str> = settings["permissions"]["allow"]
        .as_array()
        .unwrap()
        .iter()
        .map(|rule| rule.as_str().unwrap())
        .collect();
    assert_eq!(
        allow,
        ["Bash(launchctl:*)", "Bash(ls:*)", &format!("Bash({prw}:*)")]
    );

    // the release that ran it, and when
    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    let time = old.memory("switch-time").expect("switch-time");

    // what you set per PR came over; the lock, the timer and the Mac marks did not
    let notes = names(&old, "SELECT name FROM serve WHERE name LIKE 'note:%' AND name NOT LIKE 'note:finding:%' ORDER BY name");
    assert_eq!(
        notes,
        ["note:after:orders#168", "note:wait:ORD-5"],
        "{notes:?}"
    );
    let switches = names(
        &old,
        "SELECT key || ' ' || name || ' ' || value FROM switches ORDER BY key, name",
    );
    assert_eq!(
        switches,
        ["orders#167 auto_fix 0", "orders#167 auto_push 0"]
    );
    let items = names(
        &old,
        "SELECT substr(key, 12) || ' ' || state FROM states WHERE tbl = 'item' ORDER BY key",
    );
    assert_eq!(
        items,
        [
            "f1 not_relevant",
            "f2 done",
            "f3 left_as_is",
            "f6 left_as_is"
        ]
    );
    for left in [
        "branchhold.json",
        "claimwait.json",
        "macwait/fix-1",
        "machold/fix-1",
        "waits.json",
    ] {
        assert!(old.state(left).exists(), "{left} stays where it is");
    }

    // the first check: no review starts, and the held PR is not merged
    github(&old);
    let check = old.s.prw(&["check", "--once"]);
    assert_eq!(check.code, 0, "{}", check.err);
    let states = names(
        &old,
        "SELECT key || ' ' || state FROM states WHERE tbl = 'pr' ORDER BY key",
    );
    assert_eq!(
        states,
        ["orders#167 waits_for_github", "orders#170 waits_for_github"]
    );
    assert_eq!(
        old.db()
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(merges(&old), 0, "{:?}", old.s.gh_calls());
    let cards = old.s.prw(&["cards", "--json"]).json();
    assert_eq!(cards["cards"][0]["merge"]["text"], "held: waits for Lena");
    let items_after = names(
        &old,
        "SELECT substr(key, 12) || ' ' || state FROM states WHERE tbl = 'item' ORDER BY key",
    );
    assert_eq!(items_after, items, "a final mark stays final");

    // a second run changes nothing, not even a wait you cleared since
    let cleared = old.s.prw(&["unwait", "orders", "167"]);
    assert_eq!(cleared.code, 0, "{}", cleared.err);
    let before = snapshot(&old);
    let again = old.switch();
    assert_eq!(again.code, 0, "{}", again.err);
    assert_eq!(snapshot(&old), before);
    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    assert_eq!(old.memory("switch-time").as_deref(), Some(time.as_str()));
    let waits = names(&old, "SELECT name FROM serve WHERE name LIKE 'note:wait:%'");
    assert!(
        waits.is_empty(),
        "the second run copies nothing twice: {waits:?}"
    );
    assert_eq!(old.calls("launchctl.log").len(), 1, "no second bootout");
}

#[test]
fn prw_serve_makes_the_switch_at_its_first_start_and_not_again() {
    let old = Old::new(CONFIG);
    old.launch_agent();
    write(
        &old.state("waits.json"),
        r#"{"ORD-5": {"who": "Lena", "what": "a question"}}"#,
    );
    let plist = old.home(&format!("Library/LaunchAgents/{LABEL}.plist"));

    let server = Server::start(&old.s, &old.env());
    server.stop();
    assert!(
        !plist.exists(),
        "the old LaunchAgent went at the first start"
    );
    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    let time = old.memory("switch-time").expect("switch-time");
    assert_eq!(
        names(&old, "SELECT name FROM serve WHERE name LIKE 'note:wait:%'"),
        ["note:wait:ORD-5"]
    );

    // the switch is made: a next start does not make it again, but a plist the old release's Install wrote back goes
    Server::start(&old.s, &old.env()).stop();
    assert_eq!(old.calls("launchctl.log").len(), 1, "no plist, no bootout");
    write(&plist, "<plist/>\n");
    Server::start(&old.s, &old.env()).stop();
    assert!(!plist.exists());
    assert_eq!(old.calls("launchctl.log").len(), 2);
    assert_eq!(old.memory("switch-time").as_deref(), Some(time.as_str()));
}

mod switch_app {
    //! The switch, part 9: the app, the page and the release as the switch leaves them. The app (`prw` itself,
    //! started as `prw window --app`) starts `bin/prw serve` and names no Python; the page `prw serve` sends has none of the old Settings dialog's parts, its gear and
    //! Connect Jira open /settings, and no file of `dashboard/` asks for the old setup state; what `bin/build-app.sh` puts in
    //! the app holds no `.sh` and no `.py` file; the release notes say the history starts empty. `prw` runs as a program in
    //! the testkit's sandbox; the test reads the app, the page and the script as files.
    use crate::common;

    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use common::server::Server;
    use common::PRW;
    use testkit::Sandbox;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn read(path: &str) -> String {
        fs::read_to_string(repo().join(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
    }

    /// The page `prw serve` sends from the repo's own `dashboard/`.
    fn the_page() -> String {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me"}"#);
        let dir = repo().join("dashboard");
        let server = Server::start(&s, &[("PRW_PAGE_DIR", &dir.to_string_lossy())]);
        let home = server.page("/");
        assert_eq!(home.code, 200, "{}", home.head);
        home.body
    }

    #[test]
    fn the_app_is_prw_itself_and_names_no_python() {
        // the app's own program is a copy of prw, started with no word as `prw window --app`
        let build = read("bin/build-app.sh");
        assert!(
            build.contains(r#"cp "$WORK/prw" "$APP/Contents/MacOS/PR Watch""#),
            "the bundle's program is not prw"
        );
        assert!(!build.contains("swiftc"), "the build still compiles Swift");
        let plist = read("crates/window/assets/Info.plist.template");
        assert!(
            plist.contains("<key>CFBundleExecutable</key><string>PR Watch</string>"),
            "the bundle does not start PR Watch"
        );
        assert!(
            plist.contains("<key>LSUIElement</key><false/>"),
            "a Dock click on a running app reaches it only with a regular activation policy"
        );
        let app = read("crates/prw/src/appshell.rs");
        for python in ["python3", "pr-watch-ctl.sh", "prwatch.py", "server.py"] {
            assert!(!app.contains(python), "the app still names {python}");
        }
        for arguments in [
            r#"["serve", "--app"]"#,
            "Serve::of(&shared.state_dir).quit()",
            "LoopButton::Reopen",
        ] {
            assert!(app.contains(arguments), "the app does not run {arguments}");
        }
    }

    #[test]
    fn the_page_has_no_old_settings_dialog_and_opens_the_new_one() {
        let page = the_page();
        // the dialog's parts, by the ids the old page drew them with
        for part in [
            r#"id="settings""#,
            r#"id="cfgNav""#,
            r#"id="cfgForm""#,
            r#"id="cfgSearch""#,
            r#"id="cfgSave""#,
            r#"id="cfgUndo""#,
            r#"id="cfgSetup""#,
            r#"id="cfgUninstall""#,
            r#"id="presetsPanel""#,
            "function loadConfig",
            "function drawConfig",
            "function sendConfig",
        ] {
            assert!(!page.contains(part), "the page still has {part}");
        }
        // the gear, a link to #settings and My tickets' Connect Jira go to the new screens, carrying the token
        assert!(
            page.contains(r#"$("gearBtn").onclick = () => openSettings()"#),
            "the gear opens /settings"
        );
        assert!(
            page.contains(r#"location.assign("/settings""#),
            "openSettings goes to /settings"
        );
        assert!(
            page.contains(r#"location.assign("/setup""#),
            "Re-run setup goes to /setup"
        );
        let tickets = read("dashboard/ui/tickettab/tickettab.js");
        assert!(
            tickets.contains(r#"onSettings: () => openSettings("jira")"#),
            "Connect Jira opens /settings/jira"
        );
        assert!(
            !tickets.contains(r##""#settings/jira""##),
            "Connect Jira still sets a hash"
        );
    }

    #[test]
    fn no_file_of_the_page_asks_for_the_old_setup_state() {
        let mut files = vec![repo().join("dashboard")];
        let mut asked = Vec::new();
        while let Some(path) = files.pop() {
            if path.is_dir() {
                for entry in fs::read_dir(&path).unwrap().flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if !["vendor", "fonts", "img"].contains(&name.as_str()) {
                        files.push(entry.path());
                    }
                }
            } else if path.extension().is_some_and(|ext| ext != "py") {
                // the page's files, not the old server's Python
                let text = fs::read_to_string(&path).unwrap_or_default();
                if text.contains("/api/setup/state") {
                    asked.push(path.display().to_string());
                }
            }
        }
        assert!(
            asked.is_empty(),
            "these still call /api/setup/state: {asked:?}"
        );
        assert!(
            !repo().join("dashboard/setup.html").exists(),
            "dashboard/setup.html is still there"
        );
    }

    /// The files `bin/build-app.sh --list` puts in a release.
    fn release_list() -> String {
        let listed = Command::new("bash")
            .arg(repo().join("bin/build-app.sh"))
            .arg("--list")
            .current_dir(repo())
            .output()
            .expect("build-app.sh runs");
        assert!(
            listed.status.success(),
            "{}",
            String::from_utf8_lossy(&listed.stderr)
        );
        String::from_utf8(listed.stdout).unwrap()
    }

    #[test]
    fn the_release_carries_no_ticket_board() {
        let listed = release_list();
        let board: Vec<&str> = listed
            .lines()
            .filter(|file| file.starts_with("plugins/") || file.starts_with(".claude-plugin"))
            .collect();
        assert!(
            board.is_empty(),
            "the release would carry the board: {board:?}"
        );
    }

    #[test]
    fn the_app_the_script_builds_holds_no_script() {
        let files = release_list();
        let files: Vec<&str> = files.lines().collect();
        let scripts: Vec<&&str> = files
            .iter()
            .filter(|file| file.ends_with(".sh") || file.ends_with(".py"))
            .collect();
        assert!(
            scripts.is_empty(),
            "the app would carry scripts: {scripts:?}"
        );
        // what prw reads of its release is there
        for needed in [
            "dashboard/index.html",
            "dashboard/ui/api.js",
            "skills-prw/prw-pr-review/SKILL.md",
            "support.json",
            "CHANGELOG.md",
        ] {
            assert!(files.contains(&needed), "the app would lack {needed}");
        }
        assert!(
            files.iter().any(|file| file.starts_with("changelog/v1.")),
            "the app would carry no release file of changelog/"
        );
        // not the old app's program, nor its skills, nor its tests
        for gone in [
            "bin/prwatch.py",
            "dashboard/server.py",
            "install.sh",
            "launchd/pr-watch.plist.template",
        ] {
            assert!(!files.contains(&gone), "the app would still carry {gone}");
        }
        assert!(
            !files
                .iter()
                .any(|file| file.starts_with("skills/") || file.starts_with("bin/")),
            "the old skills or bin/ would ship"
        );
    }

    #[test]
    fn the_release_notes_say_the_history_starts_empty() {
        let release = fs::read_dir(repo().join("changelog"))
            .unwrap()
            .filter_map(|file| fs::read_to_string(file.ok()?.path()).ok())
            .find(|text| text.contains("### PR Watch runs on prw"))
            .expect("the switch release's file in changelog/");
        assert!(
        release.contains(
            "- **Changed** Your history starts empty. Older history stays in the old app's logs until the next update deletes them."
        ),
        "the Changed line about the empty history"
    );
    }
}

mod switch_old_files {
    //! The first update after the switch deletes the old app's files, once. `prw` runs as a program in a temp HOME with a
    //! fake launchctl, a fake tmux and real git on a temp bare remote. The switch release (v1.9.0) deletes nothing; the
    //! first start of a newer one (v1.10.0) deletes the old app's names, its worktrees that hold no work, its old
    //! backups, and what a back-out brought again; a second start and a still newer one change nothing. The test keeps
    //! its own copy of the list of names.
    use crate::common;

    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant, UNIX_EPOCH};

    use common::gitworld::git;
    use common::server::Server;
    use common::switchworld::{old_settings, write, Old, LABEL};
    use testkit::git_remote;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    /// 2026-10-20T10:00:00Z, when the switch was made; the update that follows is five days later.
    const SWITCHED: &str = "2026-10-20T10:00:00Z";
    const UPDATED: &str = "2026-10-25T10:00:00Z";
    const SWITCHED_SECS: u64 = 1_792_490_400;
    const DAY: u64 = 86_400;

    /// (the name as the item lists it, a file or folder that matches it). 93 names, in the item's five kinds.
    type Names = &'static [(&'static str, &'static str)];

    const LOGS: Names = &[
        ("actions.log", "actions.log"),
        ("events.log", "events.log"),
        ("settings.log", "settings.log"),
        ("state-machine.log", "state-machine.log"),
        ("sessions.log", "sessions.log"),
        ("rebase-now.log", "rebase-now.log"),
        ("errors.log", "errors.log"),
        ("errors.log.1", "errors.log.1"),
        ("errors-history.log", "errors-history.log"),
        ("errors-history.log.1", "errors-history.log.1"),
        ("archive/", "archive/"),
    ];
    const OUTPUT: Names = &[
        ("dashboard.out", "dashboard.out"),
        ("pr-watchd.out", "pr-watchd.out"),
        ("watcher-stuck-*.txt", "watcher-stuck-9.txt"),
    ];
    const JSON: Names = &[
        ("at-once.json", "at-once.json"),
        ("review-count.json", "review-count.json"),
        (".reported.json", ".reported.json"),
        ("after.json", "after.json"),
        ("waits.json", "waits.json"),
        ("answerclock.json", "answerclock.json"),
        ("authors.json", "authors.json"),
        ("autofix.json", "autofix.json"),
        ("branchhold.json", "branchhold.json"),
        ("check-steps.json", "check-steps.json"),
        ("checksessions.json", "checksessions.json"),
        ("conflictsessions.json", "conflictsessions.json"),
        ("claimwait.json", "claimwait.json"),
        ("session-now.json", "session-now.json"),
        ("devstarts.json", "devstarts.json"),
        ("clashes.json", "clashes.json"),
        ("dashboard-cards.json", "dashboard-cards.json"),
        ("fixmove-seen.json", "fixmove-seen.json"),
        ("fixmove-told.json", "fixmove-told.json"),
        ("fixpush.json", "fixpush.json"),
        ("health.json", "health.json"),
        ("heard.json", "heard.json"),
        ("locks-left.json", "locks-left.json"),
        ("main-ci.json", "main-ci.json"),
        ("needsyou.json", "needsyou.json"),
        ("oldstate.json", "oldstate.json"),
        ("paused.json", "paused.json"),
        ("refs.json", "refs.json"),
        ("sessionnames.json", "sessionnames.json"),
        ("settle.json", "settle.json"),
        ("skill-clashes.json", "skill-clashes.json"),
        ("talk.json", "talk.json"),
        ("tell.json", "tell.json"),
        ("tell-unknown.json", "tell-unknown.json"),
        ("ticketroots.json", "ticketroots.json"),
        ("ticketsessions.json", "ticketsessions.json"),
        ("update.json", "update.json"),
        ("watch-owner.json", "watch-owner.json"),
    ];
    const RECORDS: Names = &[
        ("background/", "background/"),
        ("review/", "review/"),
        ("runs/", "runs/"),
        ("jobs/", "jobs/old-copy.txt"),
        ("app-old/", "app-old/"),
        ("launch-settings/", "launch-settings/"),
        ("sessionmodes/", "sessionmodes/"),
        ("devgrants/", "devgrants/"),
        ("claims/", "claims/"),
        ("self-review/", "self-review/"),
        ("gh-etags/", "gh-etags/"),
        ("states/", "states/"),
        ("macwait/", "macwait/fix-1"),
        ("machold/", "machold/"),
        ("myprs/", "myprs/"),
        ("merged/", "merged/"),
        ("automerge/", "automerge/"),
        ("rebase/", "rebase/"),
        ("conflicts/", "conflicts/"),
        ("failing-checks/", "failing-checks/"),
        ("handed/", "handed/"),
        ("reviewask/", "reviewask/"),
        ("team-comments/", "team-comments/"),
        ("usage/", "usage/"),
        ("tickets/", "tickets/"),
        ("chats/", "chats/old.json"),
        ("newticket/", "newticket/"),
        ("channels/", "channels/"),
        ("refs-reads/", "refs-reads/"),
        ("sessions/*.offsets", "sessions/abc.offsets"),
        ("pulse/", "pulse/"),
    ];
    const MARKS: Names = &[
        ("*.lock", "orders.json.lock"),
        ("*.broken", "talk.json.broken"),
        (".pr-watchd.*", ".pr-watchd.pid"),
        (".dashboard-pids", ".dashboard-pids"),
        ("config.dry-run.json", "config.dry-run.json"),
        (".dashboard.json", ".dashboard.json"),
        (".release-etag", ".release-etag"),
        (".update-*", ".update-lock"),
        (".scripts-gone", ".scripts-gone"),
        (".icon-poke", ".icon-poke"),
    ];
    const KINDS: [(&str, Names); 5] = [
        ("logs and archives", LOGS),
        ("program output", OUTPUT),
        ("JSON state", JSON),
        ("record folders", RECORDS),
        ("marks and locks", MARKS),
    ];
    /// prw's own table names this one, so it stays although the item's list has it (`paths::ENTRIES`: refs.json).
    const PRW_OWN: &str = "refs.json";

    /// What stays: yours, and prw's. (path, text)
    const STAYS: [(&str, &str); 16] = [
        ("config.json.bak", "{\"me\": \"before\"}\n"),
        ("instructions/review.md", "my words\n"),
        ("presets.json", "{}\n"),
        ("ui.json", "{\"look\": \"dark\"}\n"),
        ("phone.json", "{}\n"),
        ("exports/prs.csv", "a,b\n"),
        ("support/bundle.zip", "zip\n"),
        ("docker/config.json", "{}\n"),
        ("docker-bin/docker", "#!/bin/sh\n"),
        ("skills/pr-fix/SKILL.md", "pr-fix, edited by me\n"),
        ("skills-base/pr-fix/SKILL.md", "pr-fix as it was\n"),
        ("skill-edits/20261001/note.md", "a kept edit\n"),
        ("hosts/v1.9.0/host", "host\n"),
        ("sessions/notes.txt", "notes\n"),
        ("macwait/777.json", "{}\n"),
        ("refs.json", "{\"orders\": \"abc\"}\n"),
    ];

    fn exists(path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn plant(old: &Old, planted: &str) {
        if planted.ends_with('/') {
            write(&old.state(&format!("{planted}inner/file.txt")), "old\n");
        } else {
            write(&old.state(planted), "{}\n");
        }
    }

    fn every_name() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
        KINDS.iter().flat_map(|(kind, names)| {
            names
                .iter()
                .map(move |(name, planted)| (*kind, *name, *planted))
        })
    }

    fn plant_all(old: &Old) {
        assert_eq!(every_name().count(), 93, "the item lists 93 names");
        for (_, _, planted) in every_name() {
            plant(old, planted);
        }
        // a link inside a folder is removed, never followed
        let outside = old.s.root().join("outside");
        write(&outside.join("keep.txt"), "not the old app's\n");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, old.state("background/link")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside, old.state("jobs/a-job")).unwrap();
        for (path, text) in STAYS {
            write(&old.state(path), text);
        }
        write(&old.home(".config/jira/token"), "secret\n");
        write(&old.home(".config/jira/own-comments"), "10001\n");
        // the path of the old copy of PR Watch that the skills' helpers used
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            old.s.root().join("PR Watch.app"),
            old.state("skills/.pr-watch"),
        )
        .unwrap();
    }

    fn set_time(path: &Path, secs: u64) {
        let file = fs::File::open(path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

    /// One old and one new Claude-settings backup, by the day they were made against the switch: 3 days old at the switch, 8 at the update.
    fn backups(old: &Old) {
        write(&old.state("backups/claude-settings-old.json"), "{}\n");
        write(&old.state("backups/claude-settings-new.json"), "{}\n");
        set_time(
            &old.state("backups/claude-settings-old.json"),
            SWITCHED_SECS - 3 * DAY,
        );
        set_time(
            &old.state("backups/claude-settings-new.json"),
            SWITCHED_SECS + DAY,
        );
    }

    /// A clone in `checkouts/` and three worktrees of it: clean, with a change, with a commit no remote has.
    fn worktrees(old: &Old) -> PathBuf {
        let s = &old.s;
        let root = s.root();
        git(s, root, &["config", "--global", "user.name", "t"]);
        git(s, root, &["config", "--global", "user.email", "t@t"]);
        let remote = git_remote(root);
        let seed = root.join("seed");
        fs::create_dir_all(&seed).unwrap();
        git(s, &seed, &["init", "-q", "-b", "main"]);
        write(&seed.join("a.txt"), "one\n");
        git(s, &seed, &["add", "."]);
        git(s, &seed, &["commit", "-q", "-m", "one"]);
        git(s, &seed, &["push", "-q", &remote.to_string_lossy(), "main"]);
        let clone = old.state("checkouts/orders");
        fs::create_dir_all(clone.parent().unwrap()).unwrap();
        git(
            s,
            root,
            &[
                "clone",
                "-q",
                "-b",
                "main",
                &remote.to_string_lossy(),
                &clone.to_string_lossy(),
            ],
        );
        for (folder, branch) in [
            (".dev", "clean"),
            (".passes", "changed"),
            (".private", "unpushed"),
        ] {
            let at = old.state(&format!("checkouts/{folder}/{branch}"));
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            git(
                s,
                &clone,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "-b",
                    branch,
                    &at.to_string_lossy(),
                    "origin/main",
                ],
            );
        }
        write(&old.state("checkouts/.passes/changed/a.txt"), "two\n");
        let unpushed = old.state("checkouts/.private/unpushed");
        write(&unpushed.join("b.txt"), "b\n");
        git(s, &unpushed, &["add", "."]);
        git(s, &unpushed, &["commit", "-q", "-m", "local only"]);
        clone
    }

    /// Every path under `dir`, links not followed.
    fn listing(dir: &Path) -> BTreeSet<String> {
        fn walk(base: &Path, dir: &Path, into: &mut BTreeSet<String>) {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                let rel = path
                    .strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                into.insert(rel);
                if fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_dir()) {
                    walk(base, &path, into);
                }
            }
        }
        let mut into = BTreeSet::new();
        walk(dir, dir, &mut into);
        into
    }

    /// The listing without what prw's own start writes.
    fn old_and_yours(old: &Old) -> BTreeSet<String> {
        listing(&old.state(""))
            .into_iter()
            .filter(|rel| {
                !["logs", "pr-watch.db", "serve."]
                    .iter()
                    .any(|own| rel.starts_with(own))
            })
            .collect()
    }

    fn env_at<'a>(old: &'a Old, version: &'a str, now: &'a str) -> Vec<(&'a str, &'a str)> {
        let mut env = old.env();
        env.push(("PRW_VERSION", version));
        env.push(("PRW_NOW", now));
        env
    }

    /// Start `prw serve` and wait for it to listen and for the clean-up behind it, if one is to run.
    fn serve(old: &Old, version: &str, now: &str, until_done: bool) {
        let env = env_at(old, version, now);
        // An earlier day's log moves to the archive before the server starts, so the daily step moves nothing and the
        // clean-up's lines stay in actions.log.
        assert_eq!(old.s.prw_with(&env, "", &["logs", "rotate"]).code, 0);
        let server = Server::start(&old.s, &env);
        let by = Instant::now();
        while until_done && old.memory("old-files-deleted").is_none() {
            assert!(
                by.elapsed() < Duration::from_secs(30),
                "the clean-up never finished"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
        // a clean-up that should not run has had its time to start
        std::thread::sleep(Duration::from_millis(600));
        server.stop();
    }

    /// Waits up to 30 s for `done`: a loaded machine runs the clean-up late.
    fn wait_for(what: &str, done: impl Fn() -> bool) {
        let by = Instant::now();
        while !done() {
            assert!(
                by.elapsed() < Duration::from_secs(30),
                "{what}: never happened"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn old_files_lines(old: &Old) -> Vec<String> {
        fs::read_to_string(old.state("logs/actions.log"))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains("old files:"))
            .map(String::from)
            .collect()
    }

    #[test]
    fn the_first_update_after_the_switch_deletes_the_old_apps_files_once() {
        let old = Old::new(CONFIG);
        plant_all(&old);
        backups(&old);
        let clone = worktrees(&old);
        let config = fs::read(old.state("config.json")).unwrap();
        let bak = fs::read(old.state("config.json.bak")).unwrap();

        // the switch release deletes nothing
        let run = old.s.prw_with(
            &env_at(&old, "v1.9.0", SWITCHED),
            "",
            &["install", "--switch"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(old.memory("switch-version").as_deref(), Some("v1.9.0"));
        let before = old_and_yours(&old);
        serve(&old, "v1.9.0", SWITCHED, false);
        assert_eq!(
            old_and_yours(&old),
            before,
            "the switch release deletes nothing"
        );
        assert!(old.memory("old-files-deleted").is_none());
        assert!(old_files_lines(&old).is_empty());
        // the update starts on a later day: its daily step would move this day's log to the archive while the clean-up
        // writes to it, and the first lines would be in the archive, not in actions.log
        fs::remove_file(old.state("logs/actions.log")).unwrap();

        // a back-out brings the old LaunchAgent, a tmux server and the old rules in Claude's settings again
        old.launch_agent();
        old.tmux(&[("review-1", "❯ done")]);
        old.claude_settings(&old_settings());

        serve(&old, "v1.10.0", UPDATED, true);
        for (kind, name, planted) in every_name() {
            if name == PRW_OWN {
                assert!(exists(&old.state(planted)), "{name} is prw's own and stays");
            } else {
                let gone = planted.trim_end_matches('/');
                assert!(!exists(&old.state(gone)), "{kind}: {name} is still there");
            }
        }
        // a folder of the old app's goes whole, but prw's table names paths in three of them: only the old part goes
        assert!(!exists(&old.state("jobs")) && !exists(&old.state("chats")));
        assert!(
            !exists(&old.state("jobs/a-job")) && exists(&old.s.root().join("outside/keep.txt"))
        );
        assert!(
            exists(&old.state("macwait/777.json")),
            "prw's own file in a folder of the old app's"
        );
        assert!(
            exists(&old.state("sessions/notes.txt")),
            "the folder stays: prw may use the name"
        );
        assert!(
            exists(&old.s.root().join("outside/keep.txt")),
            "a link is removed, not followed"
        );
        assert!(!exists(&old.state("skills/.pr-watch")));
        assert!(!exists(&old.state("backups/claude-settings-old.json")));
        assert!(exists(&old.state("backups/claude-settings-new.json")));

        // what stays
        for (path, _) in STAYS {
            assert!(exists(&old.state(path)), "{path} was deleted");
        }
        assert_eq!(fs::read(old.state("config.json")).unwrap(), config);
        assert_eq!(fs::read(old.state("config.json.bak")).unwrap(), bak);
        assert!(exists(&old.home(".config/jira/token")));
        assert!(exists(&old.home(".config/jira/own-comments")));
        assert!(exists(&clone.join("a.txt")), "the clone");
        assert!(exists(&old.state("pr-watch.db")));

        // the worktrees: the clean one is gone and the clone does not name it; the other two hold work
        assert!(!exists(&old.state("checkouts/.dev/clean")));
        assert!(exists(&old.state("checkouts/.passes/changed/a.txt")));
        assert!(exists(&old.state("checkouts/.private/unpushed/b.txt")));
        let listed = git(&old.s, &clone, &["worktree", "list"]);
        assert!(!listed.contains(".dev/clean"), "{listed}");
        assert!(
            listed.contains(".passes/changed") && listed.contains(".private/unpushed"),
            "{listed}"
        );

        // the back-out's leavings: the plist, the tmux server, the old rules
        assert!(!exists(
            &old.home(&format!("Library/LaunchAgents/{LABEL}.plist"))
        ));
        assert!(old
            .calls("launchctl.log")
            .iter()
            .any(|call| call[0] == "bootout"));
        assert!(old
            .calls("tmux.log")
            .iter()
            .any(|call| call.contains(&"kill-server".to_string())));
        let rules = old.settings()["permissions"]["allow"].to_string();
        assert!(!rules.contains("pr-watch-ctl.sh"), "{rules}");

        // the log: one line per kind, one per worktree kept
        let lines = old_files_lines(&old);
        for (kind, _) in KINDS {
            let found = lines
                .iter()
                .filter(|line| line.contains(&format!("old files: {kind}:")))
                .count();
            assert_eq!(found, 1, "{kind}: {lines:?}");
        }
        for kind in ["skills path", "old backups", "worktrees"] {
            let found = lines
                .iter()
                .filter(|line| line.contains(&format!("old files: {kind}:")))
                .count();
            assert_eq!(found, 1, "{kind}: {lines:?}");
        }
        let kept: Vec<_> = lines.iter().filter(|line| line.contains("kept")).collect();
        assert_eq!(kept.len(), 2, "{lines:?}");
        assert!(
            kept.iter().any(|line| line.contains("changed"))
                && kept.iter().any(|line| line.contains("unpushed"))
        );
        let version = old.memory("old-files-deleted").unwrap();
        assert!(version.starts_with("v1.10.0 "), "{version}");

        // a second start, and a still newer one, change nothing
        let after = old_and_yours(&old);
        serve(&old, "v1.10.0", UPDATED, false);
        serve(&old, "v1.11.0", UPDATED, false);
        assert_eq!(old_and_yours(&old), after);
        assert_eq!(old_files_lines(&old), lines);
        assert_eq!(old.memory("old-files-deleted").unwrap(), version);
    }

    #[test]
    fn with_no_switch_nothing_is_deleted_and_a_dry_run_lists_and_changes_nothing() {
        let old = Old::new(CONFIG);
        plant_all(&old);
        backups(&old);
        let before = old_and_yours(&old);

        // no switch-version row: no old app to speak of
        let run = old.s.prw_with(
            &env_at(&old, "v1.10.0", UPDATED),
            "",
            &["install", "--old-files"],
        );
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        assert_eq!(old_and_yours(&old), before);
        let run = old.s.prw_with(
            &env_at(&old, "v1.10.0", UPDATED),
            "",
            &["install", "--old-files", "--dry-run"],
        );
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        assert!(!run.out.contains("waits.json"), "{}", run.out);
        assert_eq!(old_and_yours(&old), before);

        // the switch is made: a dry run names what would go and deletes nothing
        let run = old.s.prw_with(
            &env_at(&old, "v1.9.0", SWITCHED),
            "",
            &["install", "--switch"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let before = old_and_yours(&old);
        let run = old.s.prw_with(
            &env_at(&old, "v1.10.0", UPDATED),
            "",
            &["install", "--old-files", "--dry-run"],
        );
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        for (_, name, planted) in every_name().filter(|(_, name, _)| *name != PRW_OWN) {
            let named = if name.ends_with('/') { name } else { planted };
            assert!(
                run.out.contains(named),
                "{named} is not named:\n{}",
                run.out
            );
        }
        assert_eq!(old_and_yours(&old), before);
        assert!(old.memory("old-files-deleted").is_none());
    }

    #[test]
    fn a_state_folder_that_is_the_home_folder_is_refused() {
        let old = Old::new(CONFIG);
        let home = old.home("");
        let run = old.s.prw_with(
            &env_at(&old, "v1.10.0", UPDATED),
            "",
            &[
                "install",
                "--old-files",
                "--state-dir",
                &home.to_string_lossy(),
            ],
        );
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(run.err.contains("home folder"), "{}{}", run.out, run.err);
    }

    /// Two Claude-settings backups, 6 and 8 days before `UPDATED`.
    fn week_backups(old: &Old) {
        let now = SWITCHED_SECS + 5 * DAY;
        write(&old.state("backups/claude-settings-6d.json"), "{}\n");
        write(&old.state("backups/claude-settings-8d.json"), "{}\n");
        set_time(&old.state("backups/claude-settings-6d.json"), now - 6 * DAY);
        set_time(&old.state("backups/claude-settings-8d.json"), now - 8 * DAY);
    }

    #[test]
    fn a_backup_goes_once_it_is_a_week_old_at_any_start_and_a_dry_run_deletes_nothing() {
        let old = Old::new(CONFIG);
        let run = old.s.prw_with(
            &env_at(&old, "v1.9.0", SWITCHED),
            "",
            &["install", "--switch"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        week_backups(&old);

        // a dry run names the 8 days old backup and deletes nothing
        let run = old.s.prw_with(
            &env_at(&old, "v1.10.0", UPDATED),
            "",
            &["install", "--old-files", "--dry-run"],
        );
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        assert!(run.out.contains("claude-settings-8d.json"), "{}", run.out);
        assert!(!run.out.contains("claude-settings-6d.json"), "{}", run.out);
        assert!(exists(&old.state("backups/claude-settings-8d.json")));

        // the first start after the switch: the 6 days old stays, the 8 days old goes
        serve(&old, "v1.10.0", UPDATED, true);
        wait_for("the 8 days old backup goes", || {
            !exists(&old.state("backups/claude-settings-8d.json"))
        });
        assert!(exists(&old.state("backups/claude-settings-6d.json")));
        wait_for("the log names the backup", || {
            old_files_lines(&old)
                .iter()
                .any(|line| line.contains("claude-settings-8d.json"))
        });
        let lines = old_files_lines(&old);
        assert!(
            lines
                .iter()
                .any(|line| line.contains("claude-settings-8d.json")),
            "the log names each backup it deletes: {lines:?}"
        );

        // a later start, the clean-up long done: the 6 days old is 8 days old now, and goes on that day
        let env = env_at(&old, "v1.10.0", "2026-10-27T10:00:00Z");
        let server = Server::start(&old.s, &env);
        wait_for("the 6 days old backup goes", || {
            !exists(&old.state("backups/claude-settings-6d.json"))
        });
        server.stop();
    }
}

mod act_switch {
    //! The switch's two acts that cannot be taken back, each on its own: the old LaunchAgent is booted out and its plist
    //! removed, and the old app's tmux server is ended, but only once no session of it is at work.
    use crate::common;

    use common::switchworld::{Old, LABEL};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn kills(old: &Old) -> usize {
        old.calls("tmux.log")
            .iter()
            .filter(|call| call.contains(&"kill-server".to_string()))
            .count()
    }

    #[test]
    fn the_old_launch_agent_is_booted_out_and_its_plist_removed() {
        let old = Old::new(CONFIG);
        old.launch_agent();
        let plist = old.home(&format!("Library/LaunchAgents/{LABEL}.plist"));

        let run = old.switch();
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(!plist.exists(), "{}", run.out);
        let calls = old.calls("launchctl.log");
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert_eq!(calls[0][0], "bootout");
        assert!(
            calls[0][1].starts_with("gui/") && calls[0][1].ends_with(&format!("/{LABEL}")),
            "{calls:?}"
        );

        // not loaded any more (launchd says so): the plist goes all the same, and a second run asks launchd nothing
        old.launch_agent();
        std::fs::remove_file(old.s.root().join("launchctl-loaded")).unwrap();
        let run = old.switch();
        assert_eq!(run.code, 0, "{}", run.err);
        assert!(!plist.exists(), "{}", run.out);
        let calls = old.calls("launchctl.log").len();
        assert_eq!(calls, 2);
        assert_eq!(old.switch().code, 0);
        assert_eq!(old.calls("launchctl.log").len(), calls, "no plist, no call");
    }

    #[test]
    fn the_old_tmux_server_ends_once_no_session_works() {
        let old = Old::new(CONFIG);
        // one session is at work, one waits for you: the server stays, and the switch says so
        old.tmux(&[
            ("review-1", "✻ Reading… (12s · esc to interrupt)"),
            ("review-2", "❯ waiting for you"),
        ]);
        let run = old.switch();
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(kills(&old), 0, "{:?}", old.calls("tmux.log"));
        assert!(run.out.contains("review-1"), "{}", run.out);
        assert_eq!(old.memory("switch-tmux").as_deref(), Some("waiting"));

        // none works any more: the next run ends the server, once
        old.tmux(&[("review-1", "❯ done"), ("review-2", "❯ waiting for you")]);
        let run = old.switch();
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(kills(&old), 1, "{:?}", old.calls("tmux.log"));
        assert_eq!(old.memory("switch-tmux").as_deref(), Some("ended"));
        assert!(!old.s.root().join("tmux-sessions").exists());
        assert_eq!(old.switch().code, 0);
        assert_eq!(kills(&old), 1, "no server, no second kill");
    }
}

mod switch_error_words {
    #[test]
    fn the_switch_errors_keep_their_words() {
        use prw_core::wire::refused;
        use prw_switch::Error;
        use std::path::PathBuf;
        let said = |error: Error| error.to_string();
        assert_eq!(
            said(Error::Store(prw_core::StoreError::NotMade {
                folder: PathBuf::from("/a"),
                why: std::io::Error::other("it said"),
            })),
            "cannot make /a: it said"
        );
        assert_eq!(said(Error::from(refused("kept"))), "kept");
        assert_eq!(
            said(Error::TooWide(PathBuf::from("/a"))),
            "/a is the home folder or the root, not prw's state folder: nothing is deleted"
        );
        assert_eq!(
            said(Error::NotAWorktree),
            "it is not a worktree (no .git file)"
        );
        assert_eq!(
            said(Error::NoRepository),
            "its .git file names no repository"
        );
        assert_eq!(said(Error::RepositoryGone), "its repository is not found");
        assert_eq!(
            said(Error::CloneGone(PathBuf::from("/a"))),
            "its clone /a is gone"
        );
    }
}
