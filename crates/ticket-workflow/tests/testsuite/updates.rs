use crate::common;
use std::fmt::Write as _;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use common::server::Server;
use common::{World, CONFIG};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use testkit::Sandbox;

const SKILL: &str = "---\nname: prw-pr-fix\n---\n# prw-pr-fix\nline one\nline two\nline three\nline four\nline five\n";
const NOTES: &str = "shared line\n";
const LOG: &str = "# Changelog\n\n## Unreleased\n\n### Not yet\n\n- **Added** later\n\n";

fn changelog(newest: &str) -> Vec<(String, String)> {
    let new = (
        "v1.1.0",
        "2026-10-30",
        "### A better thing\n\n- **Added** It does more.\n",
    );
    let old = [
        (
            "v1.0.0",
            "2026-10-20",
            "### The first\n\n- **Added** It starts.\n",
        ),
        (
            "v0.9.0",
            "2026-10-10",
            "### Before\n\n- **Fixed** An old thing.\n",
        ),
    ];
    let releases: Vec<_> = if newest == "v1.1.0" {
        std::iter::once(new).chain(old).collect()
    } else {
        old.to_vec()
    };
    let lines: String = releases.iter().fold(String::new(), |mut out, (v, day, _)| {
        let _ = writeln!(out, "- [{v}](changelog/{v}.md) · {day} · x");
        out
    });
    let mut files = vec![(
        "CHANGELOG.md".to_string(),
        format!("{LOG}## 2026-10\n\n{lines}"),
    )];
    files.extend(releases.iter().map(|(v, day, body)| {
        (
            format!("changelog/{v}.md"),
            format!("## {v} · {day}\n\n{body}"),
        )
    }));
    files
}

fn release_files(version: &str) -> Vec<(&'static str, String)> {
    let new = version == "v1.1.0";
    let mut files = vec![
        ("VERSION", version.into()),
        ("UPSTREAM", "github.com/acme/pr-watch".into()),
        ("marker.txt", if new { "new" } else { "old" }.into()),
        (
            "skills/prw-pr-fix/SKILL.md",
            if new {
                SKILL.replace("line one", "line one of the release")
            } else {
                SKILL.into()
            },
        ),
        (
            "skills/prw-pr-fix/NOTES.md",
            if new {
                "shared line of the release\n".into()
            } else {
                NOTES.into()
            },
        ),
    ];
    files.extend(
        changelog(version)
            .into_iter()
            .map(|(path, text)| (Box::leak(path.into_boxed_str()) as &'static str, text)),
    );
    if new {
        for name in ["pr-new", "prw-ticket-workflow", "pr-mine"] {
            files.push((
                Box::leak(format!("skills/{name}/SKILL.md").into_boxed_str()),
                format!("# {name}\n"),
            ));
        }
    }
    files
}

const INSIDE: &str = "Contents/Resources/pr-watch";

fn put_app(apps: &Path, version: &str) -> PathBuf {
    let app = apps.join("PR Watch.app");
    for (path, text) in release_files(version) {
        let file = app.join(INSIDE).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    app
}

fn put_archive(folder: &Path, wrong: bool) -> (PathBuf, PathBuf) {
    fs::create_dir_all(folder).unwrap();
    let archive = folder.join("PR-Watch-v1.1.0.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
    for (path, text) in release_files("v1.1.0") {
        zip.start_file(
            format!("PR Watch.app/{INSIDE}/{path}"),
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    let digest: String =
        Sha256::digest(fs::read(&archive).unwrap())
            .iter()
            .fold(String::new(), |mut out, byte| {
                let _ = write!(out, "{byte:02x}");
                out
            });
    let digest = if wrong { "0".repeat(64) } else { digest };
    let sha = folder.join("PR-Watch-v1.1.0.zip.sha256");
    fs::write(&sha, format!("{digest}  PR-Watch-v1.1.0.zip\n")).unwrap();
    (archive, sha)
}

fn asset(name: &str) -> Value {
    json!({"name": name, "browser_download_url": format!("https://example.test/{name}")})
}

fn gh_world(s: &Sandbox, files: &(PathBuf, PathBuf)) {
    gh_world_cut(s, files, None);
}

fn gh_world_cut(s: &Sandbox, files: &(PathBuf, PathBuf), cut_zip: Option<usize>) {
    let entry = |tag: &str, beta: bool, body: &str| {
        json!({"tag_name": tag, "draft": false, "prerelease": beta, "published_at": "2026-10-30T10:00:00Z",
            "body": body, "html_url": format!("https://example.test/{tag}"),
            "assets": [asset(&format!("PR-Watch-{tag}.zip")), asset(&format!("PR-Watch-{tag}.zip.sha256"))]})
    };
    let list = json!([
        entry("v1.2.0", true, "a beta"),
        entry(
            "v1.1.0",
            false,
            "### A better thing\n\n- **Added** It does more."
        ),
        entry("v1.0.0", false, "### The first")
    ]);
    let tag_release = json!({
        "assets": [
            {"name": "PR-Watch-v1.1.0.zip", "url": "repos/acme/pr-watch/releases/assets/101"},
            {"name": "PR-Watch-v1.1.0.zip.sha256", "url": "repos/acme/pr-watch/releases/assets/102"}
        ]
    });
    let mut zip_entry = json!({
        "call": "GET repos/acme/pr-watch/releases/assets/101",
        "has": ["accept: application/octet-stream"],
        "file": files.0
    });
    if let Some(bytes) = cut_zip {
        zip_entry["cut_after_bytes"] = json!(bytes);
    }
    s.world(
        &json!({"answers": [
            {"call": "GET repos/acme/pr-watch/releases?per_page=30", "body": list},
            {"call": "GET repos/acme/pr-watch/releases/tags/v1.1.0", "body": tag_release},
            zip_entry,
            {"call": "GET repos/acme/pr-watch/releases/assets/102", "has": ["accept: application/octet-stream"], "file": files.1}
        ]})
        .to_string(),
    );
}

struct Setup {
    w: World,
    app: PathBuf,
    release: String,
}

impl Setup {
    fn new(config: &str) -> Setup {
        let w = World::new(config);
        fs::remove_dir_all(w.s.state().join("session-skills")).unwrap();
        w.s.install("fake-installer", "codesign");
        let app = put_app(&w.s.root().join("Apps"), "v1.0.0");
        let release = app.join(INSIDE).to_string_lossy().into_owned();
        Setup { w, app, release }
    }

    fn env(&self) -> Vec<(&str, &str)> {
        vec![("PRW_RELEASE_DIR", self.release.as_str())]
    }

    fn prw(&self, words: &[&str]) -> testkit::Run {
        self.w.run(&self.env(), "", words)
    }

    fn marker(&self) -> String {
        fs::read_to_string(self.app.join(INSIDE).join("marker.txt")).unwrap()
    }

    fn actions(&self) -> String {
        fs::read_to_string(self.w.s.state().join("logs/actions.log")).unwrap_or_default()
    }

    fn job(&self) {
        if !self.w.s.state().join("session-skills").exists() {
            self.w.install_session_skills();
        }
        let folder = self.w.folder("orders-121");
        let at = folder.to_str().unwrap();
        self.w.start(
            "fix121",
            "fix",
            &[
                "--repo", "orders", "--pr", "121", "--ticket", "PRJ-1", "--folder", at,
            ],
        );
    }
}

#[cfg(unix)]
#[test]
fn an_update_installs_the_skills_new_in_its_release_and_removes_the_retired() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    gh_world(s, &put_archive(&s.root().join("assets"), false));
    assert_eq!(up.prw(&["install", "--skills"]).code, 0);
    let links = s.home().join(".claude/skills");
    fs::create_dir_all(&links).unwrap();
    let state = s.state();
    for top in ["skills", "skills-base"] {
        let folder = state.join(top).join("simple-message");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("SKILL.md"), "Moved into writing-std.\n").unwrap();
    }
    std::os::unix::fs::symlink(
        state.join("skills/simple-message"),
        links.join("simple-message"),
    )
    .unwrap();
    fs::create_dir_all(links.join("pr-mine")).unwrap();
    fs::write(links.join("pr-mine/SKILL.md"), "mine\n").unwrap();

    let done = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(done["ok"], true, "{done}");
    let steps = done["steps"].to_string();
    assert!(steps.contains("skills: merged by v1.1.0"), "{steps}");
    assert!(
        up.actions()
            .contains("1 installed, 1 removed, 0 kept as yours"),
        "{}",
        up.actions()
    );
    assert!(state.join("skills/pr-new/SKILL.md").is_file());
    assert!(state.join("skills-base/pr-new/SKILL.md").is_file());
    assert_eq!(
        fs::read_link(links.join("pr-new")).unwrap(),
        state.join("skills/pr-new")
    );
    assert!(!state.join("skills/ticket-workflow").exists());
    assert!(fs::symlink_metadata(links.join("prw-ticket-workflow")).is_err());
    assert_eq!(
        fs::read_to_string(links.join("pr-mine/SKILL.md")).unwrap(),
        "mine\n"
    );
    assert!(!state.join("skills/pr-mine").exists());
    assert!(fs::symlink_metadata(links.join("simple-message")).is_err());
    assert!(!state.join("skills/simple-message").exists());
    assert!(!state.join("skills-base/simple-message").exists());
}

#[test]
fn update_skills_merges_the_installed_skills_again_and_names_a_skill_with_no_base() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    assert_eq!(up.prw(&["install", "--skills"]).code, 0);
    let copy = s.state().join("skills/prw-pr-fix");
    fs::write(copy.join("SKILL.md"), "mine\n").unwrap();
    fs::remove_dir_all(s.state().join("skills-base/prw-pr-fix")).unwrap();
    let done = up.prw(&["update", "skills", "--json"]);
    assert_eq!(done.code, 0, "{}", done.err);
    let said = done.json();
    assert_eq!(said["ok"], true, "{said}");
    let line = said["steps"].to_string();
    assert!(
        line.contains("1 kept as yours (prw-pr-fix has no base, not merged)"),
        "{line}"
    );
    assert_eq!(fs::read_to_string(copy.join("SKILL.md")).unwrap(), "mine\n");
    assert!(
        up.actions().contains("prw-pr-fix has no base"),
        "{}",
        up.actions()
    );
}

#[test]
fn an_update_download_cut_in_the_middle_leaves_nothing_changed_and_next_try_installs() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let files = put_archive(&s.root().join("assets"), false);

    gh_world_cut(s, &files, Some(64));
    let cut = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(cut["ok"], false, "{cut}");
    assert_eq!(up.marker(), "old");
    assert_eq!(
        fs::read_to_string(up.app.join(INSIDE).join("VERSION")).unwrap(),
        "v1.0.0"
    );
    let left: Vec<_> = fs::read_dir(s.state())
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(".update-"))
        .collect();
    assert!(left.is_empty(), "the half download is swept: {left:?}");
    assert!(!s.root().join("Apps/.PR Watch.old.app").exists());

    gh_world(s, &files);
    let done = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["updated"], true, "{done}");
    assert_eq!(up.marker(), "new");
    assert_eq!(
        fs::read_to_string(up.app.join(INSIDE).join("VERSION")).unwrap(),
        "v1.1.0"
    );
}

#[test]
fn an_update_is_found_held_checked_swapped_and_its_skills_merged() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let files = put_archive(&s.root().join("assets"), false);
    gh_world(s, &files);

    assert_eq!(up.prw(&["install", "--skills"]).code, 0);
    let copy = s.state().join("skills/prw-pr-fix");
    fs::write(
        copy.join("SKILL.md"),
        SKILL.replace("line five", "line five of mine"),
    )
    .unwrap();
    fs::write(copy.join("NOTES.md"), "shared line of mine\n").unwrap();

    let looked = up.prw(&["update", "check", "--json"]);
    assert_eq!(looked.code, 0, "{}", looked.err);
    let answer = looked.json();
    assert_eq!(answer["ok"], true, "{answer}");
    let found = &answer["update"];
    assert_eq!(found["newVersion"], "v1.1.0", "{found}");
    assert_eq!(found["version"], "v1.0.0");
    assert_eq!(found["behind"], 1);
    assert_eq!(found["changes"][0]["title"], "v1.1.0");
    assert_eq!(answer["message"], "v1.1.0 is available");
    assert!(found["checkedAt"].is_string(), "{found}");

    up.job();

    gh_world(s, &put_archive(&s.root().join("assets"), true));
    let bad = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(bad["ok"], false, "{bad}");
    let said = bad["message"].as_str().unwrap();
    assert!(said.contains("SHA-256") && !said.contains('\n'), "{said}");
    assert_eq!(up.marker(), "old");
    let left: Vec<_> = fs::read_dir(s.state())
        .unwrap()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(".update-"))
        .collect();
    assert!(left.is_empty(), "the download is swept: {left:?}");

    gh_world(s, &put_archive(&s.root().join("assets"), false));
    let done = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(
        (done["from"].as_str(), done["to"].as_str()),
        (Some("v1.0.0"), Some("v1.1.0"))
    );
    assert_eq!(done["updated"], true);
    assert_eq!(up.marker(), "new");
    assert_eq!(
        fs::read_to_string(up.app.join(INSIDE).join("VERSION")).unwrap(),
        "v1.1.0"
    );
    assert!(
        !s.root().join("Apps/.PR Watch.old.app").exists(),
        "the old app is gone"
    );
    let updated: Vec<_> = up
        .actions()
        .lines()
        .filter(|line| line.contains("update v1.0.0 -> v1.1.0"))
        .map(String::from)
        .collect();
    assert_eq!(updated.len(), 1, "{}", up.actions());
    if cfg!(target_os = "macos") {
        let calls = s.installer_calls();
        assert!(
            calls
                .iter()
                .any(|call| call.first().is_some_and(|first| first == "--verify")),
            "the signature is verified: {calls:?}"
        );
    }
    let merged = fs::read_to_string(copy.join("SKILL.md")).unwrap();
    assert!(
        merged.contains("line one of the release") && merged.contains("line five of mine"),
        "{merged}"
    );
    assert_eq!(
        fs::read_to_string(copy.join("NOTES.md")).unwrap(),
        "shared line of mine\n"
    );
    assert_eq!(
        fs::read_to_string(copy.join("NOTES.md.new")).unwrap(),
        "shared line of the release\n"
    );
    let errors = up.prw(&["errors", "--json"]).json();
    let skills: Vec<_> = errors["errors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|one| one["source"] == "skills")
        .collect();
    assert_eq!(skills.len(), 1, "said once in Errors: {errors}");
    assert!(
        skills[0]["message"].as_str().unwrap().contains("NOTES.md"),
        "{errors}"
    );

    let again = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(
        (again["ok"].clone(), again["updated"].clone()),
        (json!(true), json!(false)),
        "{again}"
    );

    let env = [("PRW_RELEASE_DIR", up.release.as_str())];
    let server = Server::start(s, &env);
    let checked = server.update_check();
    assert_eq!(checked.code, 200, "{}", checked.body);
    assert_eq!(checked.json()["message"], "up to date");
    assert_eq!(
        server.page("/api/status").json()["update"]["version"],
        "v1.1.0"
    );
    let titles = |query: &str| -> Vec<String> {
        let reply = server.page(&format!("/api/whatsnew?{query}")).json();
        assert_eq!(reply["ok"], true, "{reply}");
        reply["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["title"].as_str().unwrap().into())
            .collect()
    };
    assert_eq!(titles("since=v0.9.0"), ["v1.1.0", "v1.0.0"]);
    assert_eq!(titles("at=v1.0.0"), ["v1.0.0"]);
    assert_eq!(titles("before=v1.0.0"), ["v0.9.0"]);
    server.stop();
}

struct QuitAtEnd<'a>(&'a Setup);

impl Drop for QuitAtEnd<'_> {
    fn drop(&mut self) {
        self.0.prw(&["quit"]);
    }
}

fn serve_release(up: &Setup, wrong: bool) -> Server {
    let s = &up.w.s;
    gh_world(s, &put_archive(&s.root().join("assets"), wrong));
    Server::start(s, &up.env())
}

fn serve_with_update(up: &Setup, wrong: bool) -> Server {
    let server = serve_release(up, wrong);
    assert_eq!(server.update_check().code, 200);
    server
}

#[test]
fn after_the_app_swapped_update_reports_restarting() {
    let up = Setup::new(CONFIG);
    let _quit = QuitAtEnd(&up);
    let server = serve_with_update(&up, false);
    let before = server.page("/api/status").json()["update"]["version"].clone();
    assert_eq!(before, "v1.0.0");

    let done = server.update_apply();
    assert_eq!(done.code, 200, "{}", done.body);
    assert_eq!(done.json()["ok"], true, "{}", done.body);
    assert_eq!(done.json()["updated"], true, "{}", done.body);
    assert_eq!(done.json()["restarting"], true, "{}", done.body);
    assert_eq!(up.marker(), "new");
    server.stop();
}

#[test]
fn nothing_restarts_when_the_swap_is_refused() {
    let up = Setup::new(CONFIG);
    let _quit = QuitAtEnd(&up);
    let server = serve_with_update(&up, true);

    let refused = server.update_apply();
    assert_eq!(refused.code, 409, "{}", refused.body);
    assert_eq!(refused.json()["restarting"], false, "{}", refused.body);
    assert_eq!(up.marker(), "old");

    assert!(server.is_running(), "it still runs");
    assert_eq!(server.page("/api/status").code, 200);
    server.stop();
}

#[test]
fn the_window_reads_the_update_line_from_prw_serve() {
    let up = Setup::new(CONFIG);
    let _quit = QuitAtEnd(&up);
    let server = serve_release(&up, false);
    let first_read_in = || server.runtime.slices.load().update_line.is_some();
    assert!(
        common::wait(first_read_in),
        "the first page read never came in"
    );
    assert_eq!(server.update_check().code, 200);
    assert!(
        common::wait(|| server.page("/api/update/line").json()["show"] == "button"),
        "the line never followed the check: {}",
        server.page("/api/update/line").body
    );

    let line = server.page("/api/update/line");
    assert_eq!(line.code, 200, "{}", line.body);
    let line = line.json();
    assert_eq!(line["show"], "button", "auto-update is off: {line}");
    assert_eq!(line["words"], "v1.1.0 available", "{line}");
    assert_eq!(
        line["dialog"]["sub"]
            .as_str()
            .unwrap()
            .split(" \u{2192} ")
            .count(),
        2,
        "{line}"
    );
}

#[test]
fn the_old_server_s_restart_word_opens_the_app_with_its_window() {
    let up = Setup::new(CONFIG);
    let shown = up.prw(&["serve", "--restarted", "--reopen", "shown"]);
    assert_eq!(shown.code, 0, "{}", shown.err);
    let hidden = up.prw(&["serve", "--restarted"]);
    assert_eq!(hidden.code, 0, "{}", hidden.err);

    let app = prw_types::hostpath::HostPath::canonical(&up.app)
        .unwrap()
        .display()
        .to_string();
    let opened: Vec<(String, String)> =
        up.w.s
            .open_calls()
            .iter()
            .filter(|call| call["what"] == "app")
            .map(|call| {
                let word = |name: &str| call[name].as_str().unwrap_or_default().to_string();
                (word("path"), word("window"))
            })
            .collect();
    assert_eq!(
        opened,
        [(app.clone(), "shown".into()), (app, "hidden".into())]
    );
}

#[cfg(unix)]
fn old_install(s: &Sandbox, plain: &str, link: &Path) {
    let old = |name: &str| {
        format!("---\nname: {name}\n---\nline one\nline two\nline three\nline four\nline five\nline six\nline seven\nline eight\n")
    };
    for (top, text) in [
        (
            "skills",
            old(plain).replace("line eight", "line eight of mine"),
        ),
        ("skills-base", old(plain)),
    ] {
        let folder = s.state().join(top).join(plain);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("SKILL.md"), text).unwrap();
    }
    fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(s.state().join("skills").join(plain), link).unwrap();
}

fn prw_release(up: &Setup, plain: &str, small: bool) {
    let folder = Path::new(&up.release)
        .join("skills")
        .join(format!("prw-{plain}"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("SKILL.md"),
        format!("---\nname: prw-{plain}\n---\nline one of the release\nline two\nline three\nline four\nline five\nline six\nline seven\nline eight\n"),
    )
    .unwrap();
    if small {
        fs::write(
            folder.join("THIN-SKILL.example.md"),
            format!("---\nname: {plain}\n---\nInvoke the `prw-{plain}` skill.\n"),
        )
        .unwrap();
    }
}

#[cfg(unix)]
#[test]
fn an_update_moves_an_installed_skill_to_its_prw_name_with_your_edits() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let release_skills = Path::new(&up.release).join("skills");
    fs::remove_dir_all(release_skills.join("prw-pr-fix")).unwrap();
    let links = s.home().join(".claude/skills");
    old_install(s, "pr-review", &links.join("pr-review"));
    old_install(s, "pr-fix", &s.state().join("session-skills/skills/pr-fix"));
    prw_release(&up, "pr-review", true);
    prw_release(&up, "pr-fix", false);

    let said = up.prw(&["update", "skills", "--json"]).json();
    assert_eq!(said["ok"], true, "{said}");
    let state = s.state();
    let copy = fs::read_to_string(state.join("skills/prw-pr-review/SKILL.md")).unwrap();
    assert!(
        copy.contains("name: prw-pr-review") && copy.contains("line eight of mine"),
        "the release's name and your edit: {copy}"
    );
    assert!(!state.join("skills/pr-review").exists());
    assert!(!state.join("skills-base/pr-review").exists());
    assert!(state.join("skills-base/prw-pr-review/SKILL.md").is_file());
    assert_eq!(
        fs::read_link(links.join("prw-pr-review")).unwrap(),
        state.join("skills/prw-pr-review")
    );
    let small = links.join("pr-review");
    assert!(!fs::symlink_metadata(&small).unwrap().is_symlink());
    assert!(fs::read_to_string(small.join("SKILL.md"))
        .unwrap()
        .contains("`prw-pr-review`"));
    let plugin = state.join("session-skills/skills");
    assert!(fs::symlink_metadata(plugin.join("pr-fix")).is_err());
    assert_eq!(
        fs::read_link(plugin.join("prw-pr-fix")).unwrap(),
        state.join("skills/prw-pr-fix")
    );
    assert!(
        fs::symlink_metadata(links.join("pr-fix")).is_err(),
        "a session-only skill has no small skill"
    );

    fs::write(small.join("SKILL.md"), "mine now\n").unwrap();
    let again = up.prw(&["update", "skills", "--json"]).json();
    assert!(
        again["steps"]
            .to_string()
            .contains("0 merged, 0 installed, 0 removed, 0 kept"),
        "{again}"
    );
    assert_eq!(
        fs::read_to_string(small.join("SKILL.md")).unwrap(),
        "mine now\n"
    );
    assert_eq!(
        fs::read_to_string(state.join("skills/prw-pr-review/SKILL.md")).unwrap(),
        copy
    );
}

#[test]
fn an_update_leaves_your_own_ticket_workflow_and_plain_folders_alone() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let links = s.home().join(".claude/skills");
    for (name, text) in [("ticket-workflow", "my steps\n"), ("tests", "my tests\n")] {
        fs::create_dir_all(links.join(name)).unwrap();
        fs::write(links.join(name).join("SKILL.md"), text).unwrap();
    }
    prw_release(&up, "tests", true);
    assert_eq!(
        up.prw(&["install", "--skills", "--ticket-workflow"]).code,
        0
    );
    let said = up.prw(&["update", "skills", "--json"]).json();
    assert_eq!(said["ok"], true, "{said}");
    for (name, text) in [("ticket-workflow", "my steps\n"), ("tests", "my tests\n")] {
        let at = links.join(name);
        assert!(!fs::symlink_metadata(&at).unwrap().is_symlink(), "{name}");
        assert_eq!(
            fs::read_to_string(at.join("SKILL.md")).unwrap(),
            text,
            "{name}"
        );
    }
    assert!(
        links.join("prw-tests").is_symlink(),
        "PR Watch's own is linked beside it"
    );
}

#[cfg(unix)]
#[test]
fn an_update_keeps_a_switched_off_skill_off_and_links_the_one_a_folder_of_yours_stood_in_for() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let release_skills = Path::new(&up.release).join("skills");
    fs::remove_dir_all(release_skills.join("prw-pr-fix")).unwrap();
    let links = s.home().join(".claude/skills");
    old_install(s, "pr-review", &links.join("pr-review"));
    fs::remove_file(links.join("pr-review")).unwrap();
    old_install(s, "tests", &links.join("tests"));
    fs::remove_file(links.join("tests")).unwrap();
    fs::create_dir_all(links.join("tests")).unwrap();
    fs::write(links.join("tests/SKILL.md"), "mine\n").unwrap();
    prw_release(&up, "pr-review", true);
    prw_release(&up, "tests", true);

    let said = up.prw(&["update", "skills", "--json"]).json();
    assert_eq!(said["ok"], true, "{said}");
    let state = s.state();
    assert!(state.join("skills/prw-pr-review/SKILL.md").is_file());
    assert!(
        fs::symlink_metadata(links.join("prw-pr-review")).is_err(),
        "switched off stays off"
    );
    assert!(fs::symlink_metadata(links.join("pr-review")).is_err());
    assert_eq!(
        fs::read_link(links.join("prw-tests")).unwrap(),
        state.join("skills/prw-tests")
    );
    assert_eq!(
        fs::read_to_string(links.join("tests/SKILL.md")).unwrap(),
        "mine\n"
    );
}

mod release_cut {
    #![cfg(unix)]
    use crate::common::PRW;

    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    use testkit::Sandbox;

    const CHANGES: &str = "# Changelog\n\nTop text.\n\n## Unreleased\n\n### A new thing\n\n- **Added** The thing.\n\n### And another\n\n- **Fixed** The other.\n\n## 2026-01\n\n- [v1.0.0](changelog/v1.0.0.md) · 2026-01-01 · Before\n";

    fn git(folder: &Path, args: &[&str]) -> Output {
        let out = Command::new("git")
            .arg("-C")
            .arg(folder)
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }

    pub(super) fn program(path: &Path, body: &str) {
        fs::write(path, format!("#!/bin/bash\n{body}")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    pub(super) fn printed(out: &Output) -> String {
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr)
    }

    fn said(out: &Output) -> String {
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    struct World {
        s: Sandbox,
        work: PathBuf,
        remote: PathBuf,
    }

    impl World {
        fn new(changes: &str) -> World {
            let s = Sandbox::new(PRW);
            let remote = s.root().join("remote.git");
            let work = s.root().join("work");
            git(
                s.root(),
                &["init", "-q", "--bare", "-b", "main", "remote.git"],
            );
            git(s.root(), &["clone", "-q", "remote.git", "work"]);
            fs::create_dir_all(work.join("bin")).unwrap();
            fs::copy(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh"),
                work.join("bin/release.sh"),
            )
            .unwrap();
            program(
            &work.join("bin/build-app.sh"),
            "dev=0 plus=0 v=\"\" out=\"\"\n\
             while [ $# -gt 0 ]; do case \"$1\" in \
             --dev) dev=1 ;; --plus) plus=1 ;; --version) v=$2; shift ;; --out) out=$2; shift ;; esac; shift; done\n\
             if [ $dev = 1 ]; then\n\
               [ \"${FAIL_DEV_BUILD:-0}\" = 1 ] && { echo \"dev build failed\" >&2; exit 1; }\n\
               for f in PR-Watch-Dev-$v.dmg PR-Watch-Dev-$v.dmg.sha256 PR-Watch-Dev-$v.zip PR-Watch-Dev-$v.zip.sha256; do \
                 echo built > \"$out/$f\"; done\n\
             elif [ $plus = 1 ]; then\n\
               [ \"${FAIL_PLUS_BUILD:-0}\" = 1 ] && { echo \"plus build failed\" >&2; exit 1; }\n\
               for f in PR-Watch-Plus-$v.dmg PR-Watch-Plus-$v.dmg.sha256 PR-Watch-Plus-$v.zip PR-Watch-Plus-$v.zip.sha256; do \
                 echo built > \"$out/$f\"; done\n\
             else\n\
               for f in PR-Watch-$v.dmg PR-Watch-$v.dmg.sha256 PR-Watch-$v.zip PR-Watch-$v.zip.sha256 pr-watch-$v pr-watch-$v.sha256 ticket-workflow-$v ticket-workflow-$v.sha256; do \
                 echo built > \"$out/$f\"; done\n\
             fi\n",
        );
            fs::write(work.join("CHANGELOG.md"), changes).unwrap();
            git(&work, &["checkout", "-q", "-B", "main"]);
            git(&work, &["add", "."]);
            git(&work, &["commit", "-q", "-m", "first"]);
            git(&work, &["tag", "-a", "v1.0.0", "-m", "v1.0.0"]);
            git(&work, &["push", "-q", "-u", "origin", "main", "v1.0.0"]);
            let stub = s.root().join("stub");
            fs::create_dir_all(&stub).unwrap();
            program(
                &stub.join("prw-dev"),
                &format!(
                    "[ \"$1 $2\" = \"run github-release\" ] || exit 2\nshift 2\necho \"$*\" >> \"{log}\"\n\
                     [ \"$1\" = \"create\" ] && for a in \"$@\"; do \
                     [ \"$prev\" = --notes-file ] && cat \"$a\" >> \"{log}\"; prev=$a; done\n\
                     [ \"$1\" = \"${{API_FAIL:-}}\" ] || exit 0\nn=$(cat \"{count}\" 2>/dev/null || echo 0)\n\
                     [ \"$n\" -lt \"${{API_FAIL_TIMES:-0}}\" ] || exit 0\necho $((n + 1)) > \"{count}\"\n\
                     echo 'no such host' >&2\nexit 1\n",
                    log = s.root().join("release-api.log").display(),
                    count = s.root().join("release-api.failed").display()
                ),
            );
            program(
                &stub.join("prw"),
                &format!(
                    "echo \"$*\" >> \"{}\"\n",
                    s.root().join("prw.log").display()
                ),
            );
            program(&stub.join("cargo"), "exit 0\n");
            World { s, work, remote }
        }

        fn release(&self, args: &[&str]) -> Output {
            self.release_with(args, &[])
        }

        fn release_with(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
            let path = format!(
                "{}:{}",
                self.s.root().join("stub").display(),
                std::env::var("PATH").unwrap_or_default()
            );
            Command::new("bash")
                .arg("bin/release.sh")
                .args(args)
                .current_dir(&self.work)
                .env("PATH", path)
                .env("RELEASE_TESTS", "true")
                .env("PR_WATCH_LOCAL_REMOTES_ONLY", "1")
                .env("PRW", self.s.root().join("stub/prw"))
                .env("RELEASE_WAIT", "0")
                .env("RELEASE_SCAN", self.s.root().join("no-scan"))
                .envs(env.iter().copied())
                .env("GIT_AUTHOR_NAME", "t")
                .env("GIT_AUTHOR_EMAIL", "t@example.com")
                .env("GIT_COMMITTER_NAME", "t")
                .env("GIT_COMMITTER_EMAIL", "t@example.com")
                .output()
                .expect("bash runs")
        }

        fn api_log(&self) -> String {
            fs::read_to_string(self.s.root().join("release-api.log")).unwrap_or_default()
        }

        fn api_calls(&self, call: &str) -> usize {
            let log = self.api_log();
            log.lines().filter(|line| line.starts_with(call)).count()
        }

        fn remote_tags(&self) -> String {
            said(&git(&self.remote, &["tag", "-l"]))
        }

        fn github_builds(&self, exit: i32) {
            let stub = self.s.root().join("stub");
            fs::rename(stub.join("prw-dev"), stub.join("prw-dev-api")).unwrap();
            program(
                &stub.join("prw-dev"),
                &format!(
                    "[ \"$2\" = release-build ] || exec \"{api}\" \"$@\"\n\
                     {{ echo \"$3 $4\"; git log -1 --format=%s; git show --name-only --format= HEAD; }} >> \"{log}\"\n\
                     v=$3 out=$5\n\
                     [ {exit} = 0 ] && for f in PR-Watch-$v PR-Watch-Plus-$v PR-Watch-Dev-$v; do \
                       for e in dmg dmg.sha256 zip zip.sha256; do echo github > \"$out/$f.$e\"; done; done\n\
                     [ {exit} = 0 ] && for f in pr-watch-$v ticket-workflow-$v; do \
                       for e in '' .sha256 .dSYM.zip; do echo github > \"$out/$f$e\"; done; done\n\
                     echo 'what GitHub said'\nexit {exit}\n",
                    api = stub.join("prw-dev-api").display(),
                    log = self.s.root().join("release-build.log").display(),
                ),
            );
            program(
                &stub.join("scan"),
                &format!(
                    "cat \"$@\" | sort -u > \"{}\"\necho CLEAN\n",
                    self.s.root().join("contents").display()
                ),
            );
        }

        fn asked_github(&self) -> String {
            fs::read_to_string(self.s.root().join("release-build.log")).unwrap_or_default()
        }

        fn scanned_contents(&self) -> String {
            fs::read_to_string(self.s.root().join("contents")).unwrap_or_default()
        }

        fn reported(&self) -> String {
            fs::read_to_string(self.s.root().join("prw.log")).unwrap_or_default()
        }

        fn cut_with_scan(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
            let scan = self.s.root().join("stub/scan");
            let mut all = vec![("RELEASE_SCAN", scan.to_str().unwrap())];
            all.extend(env);
            self.release_with(args, &all)
        }

        fn assert_untouched(&self, base: &str) {
            assert_eq!(self.remote_tags(), "v1.0.0");
            assert_eq!(said(&git(&self.work, &["tag", "-l"])), "v1.0.0");
            for (folder, rev) in [(&self.work, "HEAD"), (&self.remote, "main")] {
                assert_eq!(said(&git(folder, &["rev-parse", rev])), base);
            }
            assert_eq!(said(&git(&self.work, &["status", "--porcelain"])), "");
            assert!(!self.work.join("changelog").exists());
            assert_eq!(self.api_calls("create "), 0);
        }
    }

    #[test]
    fn files_github_built_are_released_and_nothing_is_built_here() {
        let w = World::new(CHANGES);
        w.github_builds(0);
        let out = w.cut_with_scan(&["v1.1.0"], &[("FAIL_DEV_BUILD", "1")]);
        assert!(out.status.success(), "{}", printed(&out));
        assert_eq!(w.scanned_contents(), "github\n");
        assert_eq!(w.api_calls("upload v1.1.0"), 1);
        assert!(w.api_log().contains("pr-watch-v1.1.0.dSYM.zip"));
        assert_eq!(w.api_calls("edit v1.1.0 --draft=false"), 1);
        assert_eq!(w.reported(), "");
    }

    #[test]
    fn what_github_did_not_build_is_built_here_and_only_a_failure_is_reported() {
        for (exit, reports) in [(3, 0), (1, 1)] {
            let w = World::new(CHANGES);
            w.github_builds(exit);
            let out = w.cut_with_scan(&["v1.1.0"], &[]);
            let log = printed(&out);
            assert!(out.status.success(), "{log}");
            assert!(log.contains("what GitHub said"), "{log}");
            assert_eq!(w.scanned_contents(), "built\n", "exit {exit}");
            let reported = w.reported();
            let told = reported.lines().filter(|line| {
                line.contains("GitHub did not build the files, so this Mac does")
                    && line.contains("--detail what GitHub said")
            });
            assert_eq!(told.count(), reports, "{reported}");
            assert_eq!(reported.lines().count(), reports, "{reported}");
        }
    }

    #[test]
    fn the_files_are_built_from_the_release_commit() {
        let w = World::new(CHANGES);
        w.github_builds(3);
        let out = w.cut_with_scan(&["v1.1.0"], &[]);
        assert!(out.status.success(), "{}", printed(&out));
        assert_eq!(
            w.asked_github(),
            "v1.1.0 --out\nRelease v1.1.0\nCHANGELOG.md\nchangelog/v1.1.0.md\n"
        );
    }

    #[test]
    fn a_failed_build_and_a_scan_stop_leave_main_the_tags_and_the_tree_as_they_were() {
        for (github, broken, code) in [
            (3, Some("FAIL_DEV_BUILD"), 1),
            (1, Some("FAIL_PLUS_BUILD"), 1),
            (0, None, 3),
            (3, None, 3),
        ] {
            let w = World::new(CHANGES);
            w.github_builds(github);
            let base = said(&git(&w.work, &["rev-parse", "HEAD"]));
            let scan = w.s.root().join("stub/scan");
            program(&scan, "echo 'STOP: 1 find'\nexit 1\n");
            let env: Vec<(&str, &str)> = broken.map(|build| (build, "1")).into_iter().collect();
            let out = w.cut_with_scan(&["v1.1.0"], &env);
            assert_eq!(out.status.code(), Some(code), "{}", printed(&out));
            w.assert_untouched(&base);
        }
    }

    #[test]
    fn a_stop_while_github_builds_starts_no_build_here() {
        let w = World::new(CHANGES);
        w.github_builds(143);
        let base = said(&git(&w.work, &["rev-parse", "HEAD"]));
        let out = w.cut_with_scan(&["v1.1.0"], &[]);
        assert_eq!(out.status.code(), Some(1), "{}", printed(&out));
        assert_eq!(w.scanned_contents(), "");
        assert_eq!(w.reported(), "");
        w.assert_untouched(&base);
    }

    #[test]
    fn a_dry_run_builds_here_and_a_resume_asks_github() {
        let w = World::new(CHANGES);
        w.github_builds(0);
        let out = w.cut_with_scan(&["v1.1.0", "--dry-run"], &[]);
        assert!(out.status.success(), "{}", printed(&out));
        assert_eq!(w.asked_github(), "");

        let cut = w.release(&["v1.1.0", "--no-dmg"]);
        assert!(cut.status.success(), "{}", printed(&cut));
        assert_eq!(w.asked_github(), "");
        let out = w.cut_with_scan(&["v1.1.0", "--resume"], &[("FAIL_DEV_BUILD", "1")]);
        assert!(out.status.success(), "{}", printed(&out));
        assert!(w
            .asked_github()
            .starts_with("v1.1.0 --out\nRelease v1.1.0\n"));
        assert_eq!(w.scanned_contents(), "github\n");
    }

    #[test]
    fn a_release_commits_what_its_tests_staged() {
        let w = World::new(CHANGES);
        let draw = "echo '# drawn' >> bin/build-app.sh && git add bin/build-app.sh";
        let out = w.release_with(&["v1.1.0", "--no-dmg"], &[("RELEASE_TESTS", draw)]);
        assert!(out.status.success(), "{}", printed(&out));
        let files = said(&git(
            &w.remote,
            &["show", "--name-only", "--format=%s", "v1.1.0^{commit}"],
        ));
        assert!(
            files.starts_with("Release v1.1.0") && files.contains("bin/build-app.sh"),
            "{files}"
        );
    }

    #[test]
    fn a_release_turns_unreleased_into_the_version_and_is_pushed_tagged_and_published() {
        let w = World::new(CHANGES);
        let out = w.release(&["v1.1.0", "--no-dmg"]);
        let log = printed(&out);
        assert!(out.status.success(), "{log}");
        assert_eq!(w.remote_tags(), "v1.0.0\nv1.1.0");
        let file = said(&git(&w.remote, &["show", "v1.1.0:changelog/v1.1.0.md"]));
        assert!(file.starts_with("## v1.1.0 · 20"), "{file}");
        assert!(
            file.contains("### A new thing")
                && file.contains("### And another")
                && !file.contains("Unreleased"),
            "{file}"
        );
        let index = said(&git(&w.remote, &["show", "v1.1.0:CHANGELOG.md"]));
        let month = said(&Command::new("date").arg("+%Y-%m").output().unwrap());
        let line = format!(
            "- [v1.1.0](changelog/v1.1.0.md) · {}",
            said(&Command::new("date").arg("+%Y-%m-%d").output().unwrap())
        );
        assert!(index.starts_with("# Changelog\n\nTop text.\n\n"), "{index}");
        assert!(
            index.contains(&format!(
                "\n## {month}\n\n{line} · A new thing; And another\n\n## 2026-01\n\n- [v1.0.0]"
            )),
            "{index}"
        );
        assert!(
            !index.contains("## Unreleased") && !index.contains("### A new thing"),
            "{index}"
        );
        assert_eq!(
            said(&git(&w.remote, &["log", "-1", "--format=%s", "main"])),
            "Release v1.1.0"
        );
        let calls = w.api_log();
        assert!(
            calls.contains("create v1.1.0 --title v1.1.0 --notes-file"),
            "{calls}"
        );
        assert!(
            calls.contains("### A new thing") && !calls.contains("## Unreleased"),
            "{calls}"
        );
    }

    #[test]
    fn a_release_in_the_month_of_the_last_one_adds_its_line_on_top_of_that_month() {
        let today = said(&Command::new("date").arg("+%Y-%m-%d").output().unwrap());
        let month = &today[..7];
        let log = format!("# Changelog\n\n## Unreleased\n\n### A \\ new thing\n\n- **Added** The thing.\n\n## {month}\n\n- [v1.0.0](changelog/v1.0.0.md) · {month}-01 · Before\n");
        let w = World::new(&log);
        let out = w.release(&["v1.1.0", "--no-dmg"]);
        assert!(out.status.success(), "{}", printed(&out));
        let index = said(&git(&w.remote, &["show", "v1.1.0:CHANGELOG.md"]));
        let want = format!("## {month}\n\n- [v1.1.0](changelog/v1.1.0.md) · {today} · A \\ new thing\n- [v1.0.0](changelog/v1.0.0.md) · {month}-01 · Before");
        assert!(
            index.ends_with(&want) && !index.contains("Unreleased\n"),
            "{index}"
        );
    }

    #[test]
    fn an_upload_that_fails_while_github_is_not_reachable_is_tried_again_until_it_passes() {
        let w = World::new(CHANGES);
        let out = w.release_with(
            &["v1.1.0"],
            &[
                ("API_FAIL", "upload"),
                ("API_FAIL_TIMES", "2"),
                ("RELEASE_REACH", "false"),
            ],
        );
        let log = printed(&out);
        assert!(out.status.success(), "{log}");
        let calls = w.api_log();
        let uploads: Vec<&str> = calls
            .lines()
            .filter(|line| line.starts_with("upload "))
            .collect();
        assert_eq!(uploads.len(), 3, "{calls}");
        assert!(
            uploads.iter().all(|line| line.contains("--clobber")),
            "{calls}"
        );
        assert_eq!(w.api_calls("edit v1.1.0 --draft=false"), 1, "{calls}");
        let waits = log.matches("GitHub is not reachable: trying again every 1 min");
        assert_eq!(waits.count(), 1, "{log}");
    }

    #[test]
    fn an_upload_that_fails_while_github_is_reachable_fails_the_cut_after_one_try() {
        let w = World::new(CHANGES);
        let out = w.release_with(
            &["v1.1.0"],
            &[
                ("API_FAIL", "upload"),
                ("API_FAIL_TIMES", "9"),
                ("RELEASE_REACH", "true"),
            ],
        );
        let log = printed(&out);
        assert!(!out.status.success(), "{log}");
        assert!(
            log.contains("the DMG was not attached, so v1.1.0 is still a draft"),
            "{log}"
        );
        let calls = w.api_log();
        assert_eq!(w.api_calls("upload "), 1, "{calls}");
        assert_eq!(w.api_calls("edit "), 0, "{calls}");
        let reported = fs::read_to_string(w.s.root().join("prw.log")).unwrap_or_default();
        assert!(
            reported.contains(
                "report Release v1.1.0: the DMG was not attached, so it is still a draft"
            ),
            "{reported}"
        );
    }

    #[test]
    fn a_create_whose_answer_was_lost_is_not_sent_again_and_the_upload_follows() {
        let w = World::new(CHANGES);
        let out = w.release_with(
            &["v1.1.0"],
            &[
                ("API_FAIL", "create"),
                ("API_FAIL_TIMES", "1"),
                ("RELEASE_REACH", "false"),
            ],
        );
        let log = printed(&out);
        assert!(out.status.success(), "{log}");
        let calls = w.api_log();
        assert_eq!(w.api_calls("create "), 1, "{calls}");
        assert_eq!(w.api_calls("view v1.1.0"), 1, "{calls}");
        assert_eq!(w.api_calls("upload "), 1, "{calls}");
        assert_eq!(w.api_calls("edit v1.1.0 --draft=false"), 1, "{calls}");
    }

    #[test]
    fn a_dry_run_changes_nothing() {
        let w = World::new(CHANGES);
        let out = w.release(&["v1.1.0", "--no-dmg", "--dry-run"]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(w.remote_tags(), "v1.0.0");
        assert_eq!(
            fs::read_to_string(w.work.join("CHANGELOG.md")).unwrap(),
            CHANGES
        );
        assert!(!w.api_log().contains("create "), "{}", w.api_log());
    }

    #[test]
    fn a_version_that_is_not_new_or_a_changelog_that_is_not_ready_stops_before_anything_is_pushed()
    {
        let w = World::new(CHANGES);
        for (version, why) in [
            ("v1.0.0", "exists already"),
            ("v0.9.0", "is not newer than v1.0.0"),
            ("1.2", "a release is named like v1.2.0"),
        ] {
            let out = w.release(&[version, "--no-dmg"]);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && err.contains(why),
                "{version}: {err}"
            );
        }
        for (changes, why) in [
            (
                "# Changelog\n\n## v1.0.0 · 2026-01-01\n\n- **Added** Before.\n",
                "does not start with a \"## Unreleased\"",
            ),
            (
                "# Changelog\n\n## Unreleased\n\n## v1.0.0 · 2026-01-01\n\n- **Added** Before.\n",
                "is empty",
            ),
        ] {
            fs::write(w.work.join("CHANGELOG.md"), changes).unwrap();
            git(&w.work, &["commit", "-q", "-a", "-m", "changes"]);
            git(&w.work, &["push", "-q"]);
            let out = w.release(&["v1.1.0", "--no-dmg"]);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(!out.status.success() && err.contains(why), "{err}");
        }
        assert_eq!(w.remote_tags(), "v1.0.0");
        assert!(!w.api_log().contains("create "));
    }

    #[test]
    fn the_host_and_repo_of_a_remote_come_from_its_address() {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/release.sh");
        let place = |address: &str| {
            let out = Command::new("bash")
                .arg("-c")
                .arg(format!(
                    "eval \"$(sed -n '/^place()/,/^}}/p' '{}')\"; place '{address}'",
                    script.display()
                ))
                .output()
                .unwrap();
            out.status.success().then(|| said(&out))
        };
        assert_eq!(
            place("git@github.com:owner/repo.git").as_deref(),
            Some("github.com/owner/repo")
        );
        assert_eq!(
            place("https://ghe.example/owner/repo").as_deref(),
            Some("ghe.example/owner/repo")
        );
        assert_eq!(
            place("ssh://git@ghe.example:2222/owner/repo.git").as_deref(),
            Some("ghe.example/owner/repo")
        );
        assert_eq!(place("/some/folder/repo.git"), None);
    }

    #[test]
    fn at_head_tags_passed_commit_and_merges_onto_moved_main() {
        let w = World::new(CHANGES);
        let passed = said(&git(&w.work, &["rev-parse", "HEAD"]));
        let other = w.s.root().join("other");
        git(
            w.s.root(),
            &[
                "clone",
                "-q",
                w.remote.to_str().unwrap(),
                other.to_str().unwrap(),
            ],
        );
        fs::write(other.join("shipped.txt"), "later\n").unwrap();
        let later_changes = CHANGES.replace(
            "## 2026-01",
            "### Later fix\n\n- **Fixed** Later.\n\n## 2026-01",
        );
        fs::write(other.join("CHANGELOG.md"), later_changes).unwrap();
        git(&other, &["add", "."]);
        git(&other, &["commit", "-q", "-m", "later shipped change"]);
        git(&other, &["push", "-q", "origin", "main"]);
        let later_sha = said(&git(&w.remote, &["rev-parse", "main"]));

        let attrs = w.s.root().join("changelog.attributes");
        fs::write(&attrs, "CHANGELOG.md merge=changelog\n").unwrap();
        let driver = w.s.root().join("stub/changelog-merge");
        program(
            &driver,
            "set -eu\nA=$2 B=$3\ntmp=$(mktemp)\n{\n  awk '/^## /{exit} {print}' \"$B\"\n  echo '## Unreleased'\n  echo ''\n  awk 'found && /^## /{exit} found{print} /^### Later fix$/{found=1; print}' \"$A\"\n  awk '/^## /{show=1} show{print}' \"$B\"\n} > \"$tmp\"\nmv \"$tmp\" \"$A\"\n",
        );
        let driver_cmd = format!("{} %O %A %B", driver.display());
        let out = w.release_with(
            &["v1.1.0", "--no-dmg", "--at-head"],
            &[
                ("GIT_CONFIG_COUNT", "2"),
                ("GIT_CONFIG_KEY_0", "core.attributesFile"),
                ("GIT_CONFIG_VALUE_0", attrs.to_str().unwrap()),
                ("GIT_CONFIG_KEY_1", "merge.changelog.driver"),
                ("GIT_CONFIG_VALUE_1", &driver_cmd),
            ],
        );
        let log = printed(&out);
        assert!(out.status.success(), "{log}");
        assert_eq!(said(&git(&w.remote, &["rev-parse", "main^1"])), later_sha);
        assert_eq!(
            said(&git(&w.remote, &["rev-parse", "main^2"])),
            said(&git(&w.remote, &["rev-parse", "v1.1.0^{commit}"]))
        );
        assert_eq!(said(&git(&w.remote, &["rev-parse", "v1.1.0^"])), passed);
        git(
            &w.remote,
            &["merge-base", "--is-ancestor", "v1.1.0", "main"],
        );
        let index = said(&git(&w.remote, &["show", "main:CHANGELOG.md"]));
        assert!(
            index.contains("## Unreleased")
                && index.contains("### Later fix")
                && index.contains("[v1.1.0](changelog/v1.1.0.md)"),
            "{index}"
        );
    }

    #[test]
    fn a_release_uploads_app_and_dev_assets_before_publishing() {
        let w = World::new(CHANGES);
        let out = w.release(&["v1.1.0"]);
        let log = printed(&out);
        assert!(out.status.success(), "{log}");
        let calls = w.api_log();
        let lines: Vec<&str> = calls.lines().collect();
        let upload_pos = lines
            .iter()
            .position(|line| line.starts_with("upload v1.1.0"))
            .unwrap_or_else(|| panic!("no upload in:\n{calls}"));
        let publish_pos = lines
            .iter()
            .position(|line| line.starts_with("edit v1.1.0 --draft=false"))
            .unwrap_or_else(|| panic!("no publish in:\n{calls}"));
        assert!(upload_pos < publish_pos, "{calls}");
        assert_eq!(w.api_calls("upload "), 1, "{calls}");
        let upload = lines[upload_pos];
        for file in [
            "PR-Watch-v1.1.0.dmg",
            "PR-Watch-v1.1.0.dmg.sha256",
            "PR-Watch-v1.1.0.zip",
            "PR-Watch-v1.1.0.zip.sha256",
            "PR-Watch-Plus-v1.1.0.dmg",
            "PR-Watch-Plus-v1.1.0.dmg.sha256",
            "PR-Watch-Plus-v1.1.0.zip",
            "PR-Watch-Plus-v1.1.0.zip.sha256",
            "pr-watch-v1.1.0",
            "pr-watch-v1.1.0.sha256",
            "ticket-workflow-v1.1.0",
            "ticket-workflow-v1.1.0.sha256",
            "PR-Watch-Dev-v1.1.0.dmg",
            "PR-Watch-Dev-v1.1.0.dmg.sha256",
            "PR-Watch-Dev-v1.1.0.zip",
            "PR-Watch-Dev-v1.1.0.zip.sha256",
        ] {
            assert!(upload.contains(file), "missing {file} in: {upload}");
        }
    }

    #[test]
    fn a_failed_dev_build_pushes_no_tag_and_creates_no_release() {
        let w = World::new(CHANGES);
        let out = w.release_with(&["v1.1.0"], &[("FAIL_DEV_BUILD", "1")]);
        let log = printed(&out);
        assert!(!out.status.success(), "{log}");
        assert_eq!(w.remote_tags(), "v1.0.0");
        assert!(!w.api_log().contains("create "), "{}", w.api_log());
    }

    #[test]
    fn a_find_in_the_built_files_takes_the_release_back() {
        let w = World::new(CHANGES);
        let before = said(&git(&w.work, &["rev-parse", "main"]));
        let scan = w.s.root().join("stub/scan");
        program(
            &scan,
            "echo a-line-of-the-report\necho 'STOP: 1 find'\nexit 1\n",
        );
        let out = w.release_with(&["v1.1.0"], &[("RELEASE_SCAN", scan.to_str().unwrap())]);
        let log = printed(&out);
        assert!(!out.status.success(), "{log}");
        assert!(log.contains("STOP: 1 find"), "{log}");
        assert_eq!(w.remote_tags(), "v1.0.0");
        assert_eq!(said(&git(&w.work, &["tag", "-l"])), "v1.0.0");
        assert_eq!(said(&git(&w.work, &["rev-parse", "main"])), before);
        assert!(!w.api_log().contains("create "), "{}", w.api_log());
    }

    #[test]
    fn the_scan_gets_every_file_that_is_uploaded() {
        let w = World::new(CHANGES);
        let scan = w.s.root().join("stub/scan");
        let seen = w.s.root().join("scanned");
        program(
            &scan,
            &format!("basename -a \"$@\" > '{}'\necho CLEAN\n", seen.display()),
        );
        let out = w.release_with(&["v1.1.0"], &[("RELEASE_SCAN", scan.to_str().unwrap())]);
        let log = printed(&out);
        assert!(out.status.success(), "{log}");
        assert!(log.contains("the built files are clean: CLEAN"), "{log}");
        let seen = fs::read_to_string(&seen).unwrap();
        let calls = w.api_log();
        let upload = calls
            .lines()
            .find(|line| line.starts_with("upload v1.1.0"))
            .unwrap_or_else(|| panic!("no upload in:\n{calls}"));
        let uploaded: Vec<&str> = upload
            .split_whitespace()
            .filter_map(|word| word.rsplit_once('/').map(|(_, name)| name))
            .collect();
        assert!(uploaded.len() > 10, "{upload}");
        for name in uploaded {
            assert!(
                seen.lines().any(|line| line == name),
                "{name} was not scanned:\n{seen}"
            );
        }
    }

    #[test]
    fn build_app_runs_plain_and_dev_builds_under_system_bash() {
        let s = Sandbox::new(PRW);
        let cargo_log = s.root().join("cargo.log");
        let fake_cargo = s.root().join("fake-cargo");
        program(
            &fake_cargo,
            &format!("echo \"$*\" >> '{}'\nexit 1\n", cargo_log.display()),
        );
        let out_dir = s.root().join("out");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/build-app.sh");

        let plain = Command::new("/bin/bash")
            .arg(&script)
            .args([
                "--version",
                "v1.1.0",
                "--arch",
                "arm64",
                "--no-dmg",
                "--out",
            ])
            .arg(&out_dir)
            .env("CARGO", &fake_cargo)
            .output()
            .unwrap();
        let plain_err = String::from_utf8_lossy(&plain.stderr);
        assert!(
            !plain_err.contains("unbound variable"),
            "plain build hit unbound variable:\n{plain_err}"
        );
        let logged = fs::read_to_string(&cargo_log).unwrap_or_default();
        assert!(
            logged.contains(
                "build --release --locked -p prw-app -p pr-watch -p ticket-workflow -p prw-host --no-default-features --target aarch64-apple-darwin"
            ),
            "plain build did not invoke cargo cleanly:\n{logged}\nstderr:\n{plain_err}"
        );
        assert!(!logged.contains("--features dev"), "{logged}");

        fs::write(&cargo_log, "").unwrap();
        let dev = Command::new("/bin/bash")
            .arg(&script)
            .args([
                "--dev",
                "--version",
                "v1.1.0",
                "--arch",
                "arm64",
                "--no-dmg",
                "--out",
            ])
            .arg(&out_dir)
            .env("CARGO", &fake_cargo)
            .output()
            .unwrap();
        let dev_err = String::from_utf8_lossy(&dev.stderr);
        assert!(
            !dev_err.contains("unbound variable"),
            "dev build hit unbound variable:\n{dev_err}"
        );
        let dev_logged = fs::read_to_string(&cargo_log).unwrap_or_default();
        assert!(
            dev_logged.contains("--features dev"),
            "dev build did not pass --features dev:\n{dev_logged}\nstderr:\n{dev_err}"
        );

        fs::write(&cargo_log, "").unwrap();
        let plus = Command::new("/bin/bash")
            .arg(&script)
            .args([
                "--plus",
                "--version",
                "v1.1.0",
                "--arch",
                "arm64",
                "--no-dmg",
                "--out",
            ])
            .arg(&out_dir)
            .env("CARGO", &fake_cargo)
            .output()
            .unwrap();
        let plus_err = String::from_utf8_lossy(&plus.stderr);
        assert!(
            !plus_err.contains("unbound variable"),
            "plus build hit unbound variable:\n{plus_err}"
        );
        let plus_logged = fs::read_to_string(&cargo_log).unwrap_or_default();
        assert!(
            plus_logged.contains(
                "build --release --locked -p prw-app -p pr-watch -p ticket-workflow -p prw-host --target aarch64-apple-darwin"
            ),
            "plus build did not invoke cargo cleanly:\n{plus_logged}\nstderr:\n{plus_err}"
        );
        assert!(
            !plus_logged.contains("--no-default-features"),
            "{plus_logged}"
        );

        fs::write(&cargo_log, "").unwrap();
        let reviews_only = Command::new("/bin/bash")
            .arg(&script)
            .args([
                "--reviews-only",
                "--version",
                "v1.1.0",
                "--arch",
                "arm64",
                "--no-dmg",
                "--out",
            ])
            .arg(&out_dir)
            .env("CARGO", &fake_cargo)
            .output()
            .unwrap();
        let reviews_err = String::from_utf8_lossy(&reviews_only.stderr);
        assert!(
            !reviews_err.contains("unbound variable"),
            "reviews-only build hit unbound variable:\n{reviews_err}"
        );
        let reviews_logged = fs::read_to_string(&cargo_log).unwrap_or_default();
        assert!(
            reviews_logged.contains("--no-default-features"),
            "reviews-only build did not pass --no-default-features:\n{reviews_logged}\nstderr:\n{reviews_err}"
        );
    }
}

mod build_app_compile {
    #![cfg(unix)]
    use super::release_cut::{printed, program};
    use crate::common::PRW;

    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use testkit::Sandbox;

    #[test]
    fn it_calls_cargo_as_a_full_build_does_and_makes_no_app() {
        let s = Sandbox::new(PRW);
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bin/build-app.sh");
        let cargo_log = s.root().join("cargo.log");
        let fake_cargo = s.root().join("fake-cargo");
        program(
            &fake_cargo,
            &format!(
                "echo \"$* RUSTFLAGS=$RUSTFLAGS CFLAGS=$CFLAGS into=$CARGO_TARGET_DIR\" >> '{}'\n",
                cargo_log.display()
            ),
        );
        let out_dir = s.root().join("out");
        let build = |words: &[&str]| {
            fs::write(&cargo_log, "").unwrap();
            let out = Command::new("/bin/bash")
                .arg(&script)
                .args(words)
                .args(["--version", "v1.1.0", "--out"])
                .arg(&out_dir)
                .env("CARGO", &fake_cargo)
                .env("CARGO_TARGET_DIR", s.root().join("target"))
                .output()
                .unwrap();
            (out, fs::read_to_string(&cargo_log).unwrap())
        };
        for edition in [&[][..], &["--plus"], &["--dev"]] {
            let (_, full) = build(edition);
            let (out, compiled) = build(&[edition, &["--compile"]].concat());
            assert!(out.status.success(), "{edition:?}: {}", printed(&out));
            assert_eq!(compiled, full, "{edition:?}");
            let calls: Vec<&str> = compiled.lines().collect();
            assert_eq!(calls.len(), 2, "{edition:?}: {compiled}");
            assert!(calls[0].contains("--target aarch64-apple-darwin"));
            assert!(calls[1].contains("--target x86_64-apple-darwin"));
            assert!(!out_dir.exists(), "{edition:?} made an out folder");
        }
        let (out, one) = build(&["--compile", "--arch", "x86_64"]);
        assert!(out.status.success(), "{}", printed(&out));
        assert_eq!(one.lines().count(), 1, "{one}");
        assert!(one.contains("--target x86_64-apple-darwin"), "{one}");
    }
}

mod updates_error_words {
    #[test]
    fn the_updates_errors_keep_their_words() {
        use prw_updates::Error;
        let said = |error: Error| error.to_string();
        assert_eq!(said(Error::Git("it said".into())), "it said");
        assert_eq!(
            said(Error::NoUpstream),
            "this copy does not say where its releases are"
        );
        assert_eq!(said(Error::NoGit), "git is not installed");
        assert_eq!(
            said(Error::NoGitCheckout),
            "git is not installed: a checkout updates through it"
        );
        assert_eq!(said(Error::from(std::io::Error::other("gone"))), "gone");
        let bad = serde_json::from_str::<serde_json::Value>("nonsense").unwrap_err();
        let text = bad.to_string();
        assert_eq!(
            said(Error::NotJson(bad)),
            format!("the release list is not JSON: {text}")
        );
    }
}
