//! The switch, part 9: the app, the page and the release as the switch leaves them. The Swift app starts `bin/prw
//! serve` and names no Python; the page `prw serve` sends has none of the old Settings dialog's parts, its gear and
//! Connect Jira open /settings, and no file of `dashboard/` asks for the old setup state; what `bin/build-app.sh` puts in
//! the app holds no `.sh` and no `.py` file; the release notes say the history starts empty. `prw` runs as a program in
//! the testkit's sandbox; the test reads the app, the page and the script as files.
mod common;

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
fn the_app_starts_prw_and_names_no_python() {
    let swift = read("app/PRWatch.swift");
    assert!(!swift.contains("python3"), "the app still names python3");
    assert!(
        !swift.contains("pr-watch-ctl.sh"),
        "the app still runs the control script"
    );
    assert!(
        !swift.contains("prwatch.py"),
        "the app still runs prwatch.py"
    );
    assert!(
        !swift.contains("server.py"),
        "the app still starts the old server"
    );
    for arguments in [
        r#"home + "/bin/prw""#,
        r#"["serve"]"#,
        r#"["quit"]"#,
        r#"["reopen"]"#,
        r#"["report", "\(message). \(hint)", "--detail", detail]"#,
    ] {
        assert!(
            swift.contains(arguments),
            "the app does not run {arguments}"
        );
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

#[test]
fn the_app_the_script_builds_holds_no_script() {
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
    let files = String::from_utf8(listed.stdout).unwrap();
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
        "skills-prw/pr-review/SKILL.md",
        "presets/default-presets.json",
        "support.json",
        "CHANGELOG.md",
    ] {
        assert!(files.contains(&needed), "the app would lack {needed}");
    }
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
    let changelog = read("CHANGELOG.md");
    let unreleased = changelog
        .split("\n## ")
        .find(|section| section.starts_with("Unreleased"))
        .expect("an Unreleased section");
    assert!(
        unreleased.contains("### PR Watch runs on prw"),
        "the switch release's section"
    );
    assert!(
        unreleased.contains(
            "- **Changed** Your history starts empty. Older history stays in the old app's logs until the next update deletes them."
        ),
        "the Changed line about the empty history"
    );
}
