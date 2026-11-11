//! Updates (part 7 of the first run, Settings and install), end to end: `prw` runs as a program in the sandbox with the
//! fake gh (the release list and the downloads), real git on temp remotes for a checkout, a fake `codesign`, and a
//! session the fake claude keeps running as the job an update waits for. The app is a folder tree under the sandbox;
//! its release is a zip of the new tree with its `.sha256`.
//! App: a newer release is found and offered (a beta is not), a running job and `ask` change nothing, a bad SHA-256
//! refuses the swap with one line, the good one swaps the app, merges the skills (a clash waits as `.new`, said once in
//! Errors) and writes one line in actions.log; What's new lists the sections. Auto: it waits for a job, then installs
//! and says so. Checkout: local changes refuse, else it is fast-forwarded to the newest release tag.
use crate::common;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::server::Server;
use common::{World, CONFIG, PRW};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use testkit::Sandbox;

const SKILL: &str = "# prw-pr-fix\nline one\nline two\nline three\nline four\nline five\n";
const NOTES: &str = "shared line\n";
const LOG: &str = "# Changelog\n\n## Unreleased\n\n### Not yet\n\n- **Added** later\n\n";

fn changelog(newest: &str) -> String {
    let new = "## v1.1.0 · 2026-10-30\n\n### A better thing\n\n- **Added** It does more.\n\n";
    let old = "## v1.0.0 · 2026-10-20\n\n### The first\n\n- **Added** It starts.\n\n\
        ## v0.9.0 · 2026-10-10\n\n### Before\n\n- **Fixed** An old thing.\n";
    if newest == "v1.1.0" {
        format!("{LOG}{new}{old}")
    } else {
        format!("{LOG}{old}")
    }
}

/// The files of one release of the app: (path under the release folder, text).
fn release_files(version: &str) -> Vec<(&'static str, String)> {
    let new = version == "v1.1.0";
    let mut files = vec![
        ("VERSION", version.into()),
        ("UPSTREAM", "github.com/acme/pr-watch".into()),
        ("CHANGELOG.md", changelog(version)),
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

/// The app of `version` as folders under `apps`.
fn put_app(apps: &Path, version: &str) -> PathBuf {
    let app = apps.join("PR Watch.app");
    for (path, text) in release_files(version) {
        let file = app.join(INSIDE).join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }
    app
}

/// The release's zip of the new app, and its `.sha256` (the digest `wrong` when asked).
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
    let digest: String = Sha256::digest(fs::read(&archive).unwrap())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let digest = if wrong { "0".repeat(64) } else { digest };
    let sha = folder.join("PR-Watch-v1.1.0.zip.sha256");
    fs::write(&sha, format!("{digest}  PR-Watch-v1.1.0.zip\n")).unwrap();
    (archive, sha)
}

fn asset(name: &str) -> Value {
    json!({"name": name, "browser_download_url": format!("https://example.test/{name}")})
}

/// The fake gh's world: the release list (a beta on top) and the downloads of v1.1.0.
fn gh_world(s: &Sandbox, files: &(PathBuf, PathBuf)) {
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
    s.world(
        &json!({"answers": [
            {"args": ["api", "repos/acme/pr-watch/releases?per_page=30"], "stdout": list.to_string()},
            {"args": ["release", "download", "v1.1.0"], "files": {
                "PR-Watch-v1.1.0.zip": files.0, "PR-Watch-v1.1.0.zip.sha256": files.1}}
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

    /// A fix session on a PR: the job an update waits for.
    fn job(&self) {
        let folder = self.w.folder("orders-121");
        let at = folder.to_str().unwrap();
        self.w.start(
            "fix121",
            "fix",
            &[
                "--repo", "orders", "--pr", "121", "--ticket", "API-1", "--folder", at,
            ],
        );
    }
}

#[test]
fn a_release_shaped_as_the_job_makes_it_is_found_as_the_update() {
    let up = Setup::new(CONFIG);
    let tag = "v1.1.0";
    let names = [
        format!("PR-Watch-{tag}.dmg"),
        format!("PR-Watch-{tag}.dmg.sha256"),
        format!("PR-Watch-{tag}.zip"),
        format!("PR-Watch-{tag}.zip.sha256"),
        format!("prw-{tag}"),
        format!("prw-{tag}.sha256"),
    ];
    let assets: Vec<Value> = names.iter().map(|name| asset(name)).collect();
    let list = json!([{"tag_name": tag, "draft": false, "prerelease": false,
        "published_at": "2026-10-30T10:00:00Z", "body": "### A better thing", "html_url": "https://example.test/v1.1.0",
        "assets": assets}]);
    up.w.s.world(
        &json!({"answers": [
            {"args": ["api", "repos/acme/pr-watch/releases?per_page=30"], "stdout": list.to_string()}]})
        .to_string(),
    );
    let answer = up.prw(&["update", "check", "--json"]).json();
    assert_eq!(answer["update"]["newVersion"], tag, "{answer}");
    assert_eq!(answer["message"], "v1.1.0 is available");
}

#[test]
fn an_update_installs_the_skills_new_in_its_release_and_removes_the_retired() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    gh_world(s, &put_archive(&s.root().join("assets"), false));
    assert_eq!(up.prw(&["install", "--skills"]).code, 0);
    let links = s.home().join(".claude/skills");
    fs::create_dir_all(&links).unwrap();
    let state = s.state();
    // A retired skill still installed, and a folder of your own named like a skill the release brings.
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
    assert!(
        steps.contains("1 installed, 1 removed, 0 kept as yours"),
        "{steps}"
    );
    // The new skill: its copy, its base and its link.
    assert!(state.join("skills/pr-new/SKILL.md").is_file());
    assert!(state.join("skills-base/pr-new/SKILL.md").is_file());
    assert_eq!(
        fs::read_link(links.join("pr-new")).unwrap(),
        state.join("skills/pr-new")
    );
    // The optional one and the folder of your own stay as they were.
    assert!(!state.join("skills/ticket-workflow").exists());
    assert!(fs::symlink_metadata(links.join("prw-ticket-workflow")).is_err());
    assert_eq!(
        fs::read_to_string(links.join("pr-mine/SKILL.md")).unwrap(),
        "mine\n"
    );
    assert!(!state.join("skills/pr-mine").exists());
    // The retired one: link, copy and base gone.
    assert!(fs::symlink_metadata(links.join("simple-message")).is_err());
    assert!(!state.join("skills/simple-message").exists());
    assert!(!state.join("skills-base/simple-message").exists());
}

#[test]
fn update_skills_merges_the_installed_skills_again_and_names_a_skill_with_no_base() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    assert_eq!(up.prw(&["install", "--skills"]).code, 0);
    // A copy of yours, and a base lost (as when a release renamed its skill).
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
fn an_update_is_found_held_checked_swapped_and_its_skills_merged() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let files = put_archive(&s.root().join("assets"), false);
    gh_world(s, &files);

    // Your copy of a skill, edited; the release changed other lines of one file and the same line of the other.
    assert_eq!(up.prw(&["install", "--skills"]).code, 0);
    let copy = s.state().join("skills/prw-pr-fix");
    fs::write(
        copy.join("SKILL.md"),
        SKILL.replace("line five", "line five of mine"),
    )
    .unwrap();
    fs::write(copy.join("NOTES.md"), "shared line of mine\n").unwrap();

    // The newer release is found and offered; the beta above it is not.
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

    // A running session does not hold Update: the bad archive below is refused for its SHA-256 alone.
    up.job();

    // A bad SHA-256 refuses the swap with one line; the old app stays and no download is left.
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

    // The good one: swapped, the skills merged, one line in actions.log.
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

    // Again: nothing to do.
    let again = up.prw(&["update", "apply", "--json"]).json();
    assert_eq!(
        (again["ok"].clone(), again["updated"].clone()),
        (json!(true), json!(false)),
        "{again}"
    );

    // The page's addresses: the check, the status and What's new, from the new release's changelog.
    let env = [("PRW_RELEASE_DIR", up.release.as_str())];
    let server = Server::start(s, &env);
    let checked = server.api("POST", "/api/update/check", &json!({}));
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

/// `prw quit` when the test ends: the serve an update started is nobody's child, so it would outlive the test.
struct QuitAtEnd<'a>(&'a Setup);

impl Drop for QuitAtEnd<'_> {
    fn drop(&mut self) {
        self.0.prw(&["quit"]);
    }
}

/// A server on the sandbox with the newer release found, ready for the page's Update.
fn serve_with_update(up: &Setup, wrong: bool) -> Server {
    let s = &up.w.s;
    gh_world(s, &put_archive(&s.root().join("assets"), wrong));
    let server = Server::start(s, &up.env());
    assert_eq!(
        server.api("POST", "/api/update/check", &json!({})).code,
        200
    );
    server
}

#[test]
fn after_the_app_swapped_prw_serve_starts_again_from_the_new_app_on_the_same_port_and_token() {
    let up = Setup::new(CONFIG);
    let _quit = QuitAtEnd(&up);
    let mut server = serve_with_update(&up, false);
    let before = server.page("/api/status").json()["update"]["version"].clone();
    assert_eq!(before, "v1.0.0");

    let done = server.api("POST", "/api/update", &json!({}));
    assert_eq!(done.code, 200, "{}", done.body);
    assert_eq!(done.json()["restarting"], true, "{}", done.body);
    assert_eq!(up.marker(), "new");

    // The old process ends; another answers on the same port with the same token, on the new version.
    assert!(
        common::wait(|| server.child.try_wait().ok().flatten().is_some()),
        "the old prw serve ended"
    );
    assert!(
        common::wait(|| {
            let listens = std::net::TcpStream::connect(("127.0.0.1", server.port)).is_ok();
            if !listens {
                return false;
            }
            let page = server.page("/api/status");
            page.code == 200 && page.json()["update"]["version"] == "v1.1.0"
        }),
        "a prw serve answers again at the same address: {}",
        up.actions()
    );
}

#[test]
fn nothing_restarts_when_the_swap_is_refused() {
    let up = Setup::new(CONFIG);
    let _quit = QuitAtEnd(&up);
    let mut server = serve_with_update(&up, true);

    let refused = server.api("POST", "/api/update", &json!({}));
    assert_eq!(refused.code, 409, "{}", refused.body);
    assert_eq!(refused.json()["restarting"], false, "{}", refused.body);
    assert_eq!(up.marker(), "old");

    // Past the second a restart would wait: the same process still serves.
    std::thread::sleep(std::time::Duration::from_secs(3));
    assert!(server.child.try_wait().unwrap().is_none(), "it still runs");
    assert_eq!(server.page("/api/status").code, 200);
}

#[test]
fn the_download_from_another_github_host_has_no_hostname_flag() {
    let up = Setup::new(r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "auto_update": true}"#);
    let s = &up.w.s;
    gh_world(s, &put_archive(&s.root().join("assets"), false));
    fs::write(
        up.app.join(INSIDE).join("UPSTREAM"),
        "git.example.com/acme/pr-watch",
    )
    .unwrap();
    assert_eq!(
        up.prw(&["update", "check", "--json"]).json()["update"]["behind"],
        1
    );
    let installed = up.prw(&["update", "auto", "--json"]).json();
    assert_eq!(
        installed["action"],
        "updated",
        "{installed}{}",
        up.actions()
    );
    assert_eq!(up.marker(), "new");
}

#[test]
fn the_automatic_update_installs_while_a_session_works_and_says_so() {
    let up = Setup::new(r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "auto_update": true}"#);
    let s = &up.w.s;
    gh_world(s, &put_archive(&s.root().join("assets"), false));
    let notices = s.root().join("notices.log");
    let notices = notices.to_str().unwrap();
    let env = [
        ("PRW_RELEASE_DIR", up.release.as_str()),
        ("PRW_NOTIFY_LOG", notices),
    ];
    let auto = || up.w.run(&env, "", &["update", "auto", "--json"]).json();

    up.job();
    let looked = up.w.run(&env, "", &["update", "check", "--json"]).json();
    assert_eq!(looked["update"]["behind"], 1, "{looked}");
    assert_eq!(
        looked["install"], true,
        "a session does not hold the page's install: {looked}"
    );
    assert!(looked["notNow"].is_null(), "{looked}");

    let installed = auto();
    assert_eq!(installed["action"], "updated", "{installed}");
    assert_eq!(up.marker(), "new");
    assert_eq!(up.w.sessions().len(), 1, "the session goes on");
    let actions = up.actions();
    assert!(
        actions.contains("auto-update v1.0.0 -> v1.1.0"),
        "{actions}"
    );
    assert!(!actions.contains("not now"), "{actions}");
    let said = fs::read_to_string(notices).unwrap();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.contains("v1.1.0"), "{said}");
    assert_eq!(auto()["action"], "none", "tried once");
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "A")
        .env("GIT_AUTHOR_EMAIL", "a@example.test")
        .env("GIT_COMMITTER_NAME", "A")
        .env("GIT_COMMITTER_EMAIL", "a@example.test")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn a_checkout_refuses_local_changes_and_is_fast_forwarded_to_the_newest_release() {
    let s = Sandbox::new(PRW);
    let remote = testkit::git_remote(s.root());
    let seed = s.root().join("seed");
    fs::create_dir_all(&seed).unwrap();
    git(&seed, &["init", "--quiet", "-b", "main"]);
    git(
        &seed,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    fs::write(seed.join("CHANGELOG.md"), changelog("v1.0.0")).unwrap();
    fs::write(seed.join("file.txt"), "one\n").unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "first"]);
    git(&seed, &["tag", "v1.0.0"]);
    git(&seed, &["push", "--quiet", "origin", "main", "--tags"]);
    let copy = s.root().join("copy");
    git(
        s.root(),
        &[
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            copy.to_str().unwrap(),
        ],
    );

    fs::write(seed.join("file.txt"), "two\n").unwrap();
    fs::write(seed.join("CHANGELOG.md"), changelog("v1.1.0")).unwrap();
    git(&seed, &["commit", "--quiet", "-am", "second"]);
    git(&seed, &["tag", "v1.1.0"]);
    git(&seed, &["push", "--quiet", "origin", "main", "--tags"]);
    let newest = git(&seed, &["rev-parse", "HEAD"]);

    let place = copy.to_string_lossy().into_owned();
    let env = [("PRW_RELEASE_DIR", place.as_str())];
    let prw = |words: &[&str]| s.prw_with(&env, "", words).json();

    let found = prw(&["update", "check", "--json"]);
    assert_eq!(found["update"]["newVersion"], "v1.1.0", "{found}");
    assert_eq!(found["update"]["version"], "v1.0.0");
    assert_eq!(found["update"]["behind"], 1);

    fs::write(copy.join("file.txt"), "mine\n").unwrap();
    let refused = prw(&["update", "apply", "--json"]);
    assert_eq!(refused["ok"], false, "{refused}");
    assert!(
        refused["message"]
            .as_str()
            .unwrap()
            .contains("local changes"),
        "{refused}"
    );
    assert_eq!(fs::read_to_string(copy.join("file.txt")).unwrap(), "mine\n");
    git(&copy, &["checkout", "--quiet", "--", "."]);

    let done = prw(&["update", "apply", "--json"]);
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(git(&copy, &["rev-parse", "HEAD"]), newest);
    assert_eq!(fs::read_to_string(copy.join("file.txt")).unwrap(), "two\n");
    let actions = fs::read_to_string(s.state().join("logs/actions.log")).unwrap();
    assert_eq!(
        actions.matches("update v1.0.0 -> v1.1.0").count(),
        1,
        "{actions}"
    );
}

/// What an old install left of a skill: the copy (one line yours), its base, and the link PR Watch made at the plain name.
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

/// The release that ships `prw-<plain>`: its first line changed, a small skill beside it for a skill that is not
/// session-only.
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

    // Again: nothing moves, nothing merges, your small skill is as it was.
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

#[test]
fn an_update_keeps_a_switched_off_skill_off_and_links_the_one_a_folder_of_yours_stood_in_for() {
    let up = Setup::new(CONFIG);
    let s = &up.w.s;
    let release_skills = Path::new(&up.release).join("skills");
    fs::remove_dir_all(release_skills.join("prw-pr-fix")).unwrap();
    let links = s.home().join(".claude/skills");
    // pr-review: switched off (copy and base, no link). tests: a real folder of yours where the link was.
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
