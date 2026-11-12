//! The first run at /setup (part 3 of the first run, Settings and install): `prw serve` runs as a program in a temp HOME
//! with the fake gh (its device login, its repos and its world of PRs), a fake brew, a fake claude and a release folder
//! of three small skills. Screen 1 only when something blocks, screen 2 for everyone, Start watching and its end.
use crate::common;

use std::fs;
use std::path::{Path, PathBuf};

use common::ghworld::{answer, node, world_for};
use common::server::{Reply, Server};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");
const NOW: &str = "2026-10-31T10:00:00Z";
const LIST: &str =
    "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member";

fn url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}")
}

/// `count` lines of a search answer: the repo's url and when the PR was made.
fn found(repo: &str, count: usize, made: &str) -> String {
    (0..count)
        .map(|_| format!("{}\t{made}\n", url(repo)))
        .collect()
}

/// The 41 repos you can see: acme/api (private), acme/web, acme/payments and 38 of others, in two owners.
fn repo_list() -> String {
    let mut lines = vec![
        "acme/api\ttrue".to_string(),
        "acme/web\tfalse".into(),
        "acme/payments\tfalse".into(),
    ];
    lines.extend((0..38).map(|n| {
        format!(
            "{}/lib-{n}\tfalse",
            if n % 2 == 0 { "zeta" } else { "beta" }
        )
    }));
    lines.join("\n") + "\n"
}

/// The open PRs of one repo, all drafts: nothing in them starts a review.
fn open(repo: &str, numbers: &[u32]) -> Vec<Value> {
    let name = repo.split('/').nth(1).unwrap();
    let prs: Vec<(u32, Value)> = numbers
        .iter()
        .map(|n| {
            (
                *n,
                node(*n, "someone", "A change", json!({"isDraft": true})),
            )
        })
        .collect();
    let list: String = numbers.iter().map(|n| format!("{n}\n")).collect();
    vec![
        answer(
            &[
                "api",
                &format!("repos/{repo}/pulls?state=open&per_page=100"),
            ],
            &[],
            list,
        ),
        answer(
            &["api", "graphql"],
            &[&format!("name={name}")],
            world_for(&prs).to_string(),
        ),
    ]
}

/// What the fake gh knows: signed in or not, who you opened and reviewed PRs for, and the 3 repos' open PRs.
fn world(signed_in: bool, mine: bool, more: Vec<Value>) -> String {
    let mut answers = more;
    answers.push(if signed_in {
        json!({"args": ["auth", "status"], "stdout": "Logged in"})
    } else {
        json!({"args": ["auth", "status"], "stderr": "You are not logged in", "code": 1})
    });
    answers.push(json!({"args": ["auth", "login"], "early": "! First copy your one-time code: 8F2A-91C3\nPress Enter to open github.com in your browser...", "until": "login-ends"}));
    answers.push(json!({"args": ["api", "user"], "stdout": "octo-reviewer\n"}));
    if mine {
        let authored = found("acme/api", 12, "2026-10-20T10:00:00Z")
            + &found("acme/web", 4, "2026-10-01T10:00:00Z")
            + &found("acme/old", 2, "2026-07-03T10:00:00Z");
        let reviewed = found("acme/api", 31, "2026-10-20T10:00:00Z")
            + &found("acme/web", 9, "2026-10-01T10:00:00Z")
            + &found("acme/payments", 6, "2026-10-02T10:00:00Z");
        answers.push(
            json!({"args": ["api", "search/issues"], "has": ["author:@me"], "stdout": authored}),
        );
        answers.push(json!({"args": ["api", "search/issues"], "has": ["reviewed-by:@me"], "stdout": reviewed}));
    } else {
        answers.push(json!({"args": ["api", "search/issues"], "stdout": ""}));
    }
    answers.push(json!({"args": ["api", LIST], "stdout": repo_list()}));
    answers.push(json!({"args": ["api", "repos/acme/ghost"], "stderr": "Could not resolve to a Repository (HTTP 404)", "code": 1}));
    answers.push(json!({"args": ["api", "repos/acme/extra"], "stdout": "{\"n\": \"acme/extra\"}"}));
    for repo in ["acme/api", "acme/web", "acme/payments"] {
        answers
            .push(json!({"args": ["api", &format!("repos/{repo}")], "stdout": "{\"n\": \"x\"}"}));
    }
    answers.extend(open("acme/api", &[1, 2, 3]));
    answers.extend(open("acme/web", &[4, 5]));
    answers.extend(open("acme/payments", &[6, 7]));
    json!({ "answers": answers }).to_string()
}

struct First {
    s: Sandbox,
    env: Vec<(String, String)>,
}

impl First {
    fn new(world: &str) -> First {
        let s = Sandbox::new(PRW);
        s.remove("claude"); // a machine without Claude Code
        fs::remove_file(s.state().join("config.json")).unwrap();
        s.world(world);
        let release = s.root().join("release");
        for name in ["prw-pr-review", "prw-write-ticket", "prw-ticket-workflow"] {
            let folder = release.join("skills").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("SKILL.md"),
                format!("# {name} of the release\n"),
            )
            .unwrap();
        }
        let bin = s.bin().to_string_lossy().into_owned();
        let system = only_git(s.root());
        let path = std::env::join_paths([bin.as_str(), system.to_str().unwrap()]).unwrap();
        let env = vec![
            (
                "PRW_RELEASE_DIR".into(),
                release.to_string_lossy().into_owned(),
            ),
            (
                "PRW_PLACES".into(),
                s.root().join("nowhere").to_string_lossy().into_owned(),
            ),
            ("PATH".into(), path.to_string_lossy().into_owned()),
            ("PRW_NOW".into(), NOW.into()),
        ];
        First { s, env }
    }

    fn serve(&self) -> Server {
        let env: Vec<(&str, &str)> = self
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        Server::start(&self.s, &env)
    }
}

/// A folder holding only git, linked from where the system keeps it: the system's own `gh` (Linux has one in
/// `/usr/bin`) must not answer for the sandbox's.
fn only_git(root: &Path) -> PathBuf {
    let folder = root.join("system");
    fs::create_dir_all(&folder).unwrap();
    let git = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|dir| dir.join(format!("git{}", std::env::consts::EXE_SUFFIX)))
        .find(|file| file.is_file())
        .expect("git is installed");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&git, folder.join("git")).unwrap();
    #[cfg(not(unix))]
    fs::copy(&git, folder.join("git.exe")).unwrap();
    folder
}

/// The reply as a browser reads it: minijinja writes a slash as `&#x2f;`.
fn decoded(mut reply: Reply) -> Reply {
    reply.body = reply.body.replace("&#x2f;", "/");
    reply
}

fn page(server: &Server, path: &str) -> Reply {
    decoded(server.get(&format!(
        "{path}{}t={}",
        common::server::join(path),
        server.token
    )))
}

/// An htmx request: the answer is a part of the page.
fn part(server: &Server, method: &str, path: &str, body: &str) -> Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let with = format!("{path}{}t={}", common::server::join(path), server.token);
    decoded(server.ask(
        method,
        &with,
        &[("Origin", &origin), ("HX-Request", "true"), FORM],
        body,
    ))
}

/// The repos that are ticked in a screen, in the order shown.
fn ticked(html: &str) -> Vec<String> {
    html.split("name=\"repo\" value=\"")
        .skip(1)
        .filter_map(|rest| {
            let (value, after) = rest.split_once('"')?;
            after
                .trim_start()
                .starts_with("checked")
                .then(|| value.to_string())
        })
        .collect()
}

fn shown(html: &str) -> Vec<String> {
    html.split("name=\"repo\" value=\"")
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(value, _)| value.to_string()))
        .collect()
}

fn wait_for(server: &Server, path: &str, text: &str) -> String {
    let ends = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while std::time::Instant::now() < ends {
        let reply = part(server, "GET", path, "");
        if reply.body.contains(text) {
            return reply.body;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    panic!(
        "{path} never said {text:?}: {}",
        part(server, "GET", path, "").body
    );
}

#[test]
fn screen_one_is_there_only_when_something_blocks_and_sign_in_shows_the_code() {
    let w = First::new(&world(false, true, vec![]));
    let server = w.serve();
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(status["configured"], false);
    assert_eq!(
        server.get(&format!("/?t={}", server.token)).code,
        303,
        "no config: the page leads to /setup"
    );

    let first = page(&server, "/setup");
    assert_eq!(first.code, 200, "{}", first.body);
    assert!(
        first.body.contains(r#"id="screen-before""#),
        "{}",
        first.body
    );
    assert!(
        first.body.contains("GitHub: not signed in") && first.body.contains("Sign in to GitHub")
    );
    assert!(
        first.body.contains("Claude Code is not installed")
            && first.body.contains(
                "Optional: without it PR Watch watches and notifies, and Claude does not review."
            )
    );
    assert!(first.body.contains("Sign in to GitHub first.") && first.body.contains("disabled"));
    assert!(
        first.body.contains("Ready: git"),
        "what is ready folds: {}",
        first.body
    );
    assert!(
        first.body.contains("window.prwatchBeforeClose") || first.body.contains("/setup/page.js")
    );
    assert!(page(&server, "/setup/page.js")
        .body
        .contains("prwatchBeforeClose"));

    let began = part(&server, "POST", "/setup/login", "host=github.com");
    assert_eq!(began.code, 200, "{}", began.body);
    let code = wait_for(&server, "/setup/before", "8F2A-91C3");
    assert!(code.contains("Your code") && code.contains("Copy code"));
    assert!(code.contains("github.com/login/device") && code.contains("Waiting for GitHub…"));
    let calls = w.s.gh_calls();
    let login = calls
        .iter()
        .find(|c| c.starts_with(&["auth".to_string(), "login".to_string()]))
        .expect("gh auth login ran");
    for word in [
        "--hostname",
        "github.com",
        "--web",
        "--git-protocol",
        "https",
        "--scopes",
        "repo,read:org",
    ] {
        assert!(login.contains(&word.to_string()), "{login:?}");
    }

    // gh ends well and the world says signed in: the row turns green and Continue goes on.
    w.s.world(&world(true, true, vec![]));
    fs::write(w.s.root().join("login-ends"), "").unwrap();
    let done = wait_for(&server, "/setup/before", "Ready: ");
    assert!(
        !done.contains("Sign in to GitHub first.") && done.contains("Continue"),
        "{done}"
    );
    let two = page(&server, "/setup/repos");
    assert!(two.body.contains(r#"id="screen-repos""#));
    server.stop();
}

#[test]
fn a_missing_gh_blocks_with_its_fix_and_a_missing_claude_is_installed_by_the_installer() {
    let w = First::new(&world(true, true, vec![]));
    fs::remove_file(
        w.s.bin()
            .join(format!("gh{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let server = w.serve();
    let first = page(&server, "/setup").body;
    assert!(
        first.contains(r#"id="screen-before""#) && first.contains("GitHub CLI"),
        "{first}"
    );
    assert!(
        first.contains("Sign in to GitHub first.") || first.contains("Continue"),
        "{first}"
    );
    assert!(
        first.contains("Install GitHub CLI") || first.contains("cli.github.com"),
        "{first}"
    );
    // The optional row's grey line sits behind its "?" once: not beside it too.
    let note = "Optional: without it PR Watch watches and notifies, and Claude does not review.";
    assert_eq!(first.matches(note).count(), 1, "{first}");
    assert!(
        first.contains(&format!(r#"<span class="tip">{note}"#))
            && !first.contains("class=\"meta\">Optional"),
        "{first}"
    );
    server.stop();

    #[cfg(any(target_os = "macos", windows))]
    {
        let w = First::new(&world(true, true, vec![]));
        w.s.install(
            "fake-installer",
            if cfg!(windows) { "winget" } else { "brew" },
        );
        let server = w.serve();
        let two = page(&server, "/setup");
        assert!(
            two.body.contains(r#"id="screen-repos""#),
            "ready: screen 2 at once"
        );
        assert!(
            two.body.contains("Install Claude Code")
                && two.body.contains("Off until Claude Code is installed."),
            "{}",
            two.body
        );
        let fixed = part(&server, "POST", "/setup/fix", "tool=claude");
        assert_eq!(fixed.code, 200, "{}", fixed.body);
        let calls = w.s.installer_calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        assert!(calls[0].join(" ").contains(if cfg!(windows) {
            "Anthropic.ClaudeCode"
        } else {
            "install --cask claude-code"
        }));
        server.stop();
    }
}

#[test]
fn screen_two_ticks_what_you_worked_in_and_searches_and_adds() {
    let w = First::new(&world(true, true, vec![]));
    let server = w.serve();
    let two = page(&server, "/setup").body;
    assert!(
        two.contains(r#"id="screen-repos""#) && !two.contains(r#"id="screen-before""#),
        "{two}"
    );
    assert!(two.contains("octo-reviewer") && two.contains("github.com") && two.contains("Change"));
    assert_eq!(
        ticked(&two),
        ["acme/api", "acme/web", "acme/payments"],
        "{two}"
    );
    assert!(
        !shown(&two).contains(&"acme/old".to_string()),
        "a PR of 120 days ago ticks nothing"
    );
    for text in [
        "12 PRs · 31 reviews",
        "4 PRs · 9 reviews",
        "6 reviews",
        "private",
        "Search all your repos (41)",
        "Your PRs and reviews, last 90 days",
        "Automatic review",
    ] {
        assert!(two.contains(text), "{text}: {two}");
    }
    let asked: Vec<String> =
        w.s.gh_calls()
            .iter()
            .filter(|c| c.contains(&"search/issues".to_string()))
            .map(|c| c.join(" "))
            .collect();
    assert!(
        asked
            .iter()
            .all(|call| call.contains("created:>=2026-08-02")
                || call.contains("updated:>=2026-08-02")),
        "{asked:?}"
    );

    // the search narrows the 41 repos and groups them by owner; what is ticked stays ticked
    let found = part(&server, "GET", "/setup/search?q=lib-1", "").body;
    assert!(
        found.contains("zeta") && found.contains("beta") && found.contains(r#"class="owner""#),
        "{found}"
    );
    assert!(
        shown(&found).iter().all(|repo| repo.contains("lib-1")),
        "{found}"
    );
    let web = part(&server, "GET", "/setup/search?q=web", "").body;
    assert_eq!(shown(&web), ["acme/web"], "{web}");

    // Add refuses a repo gh cannot read with gh's reason, and takes another, ticked
    let ghost = part(&server, "POST", "/setup/add", "add=acme%2Fghost");
    assert!(
        ghost.body.contains("Could not resolve to a Repository") && ticked(&ghost.body).is_empty(),
        "{}",
        ghost.body
    );
    let extra = part(&server, "POST", "/setup/add", "add=acme%2Fextra");
    assert_eq!(ticked(&extra.body), ["acme/extra"], "{}", extra.body);

    // Automatic review is off and dimmed while claude is missing
    assert!(
        two.contains("Off until Claude Code is installed.") && two.contains("Install Claude Code"),
        "{two}"
    );
    w.s.install("fake-tty", "claude");
    let with = page(&server, "/setup").body;
    assert!(
        !with.contains("Off until Claude Code is installed.")
            && with.contains(r#"name="review" checked"#),
        "{with}"
    );
    server.stop();

    // With none of your PRs nothing is ticked, and it says so.
    let w = First::new(&world(true, false, vec![]));
    let server = w.serve();
    let none = page(&server, "/setup").body;
    assert!(
        ticked(&none).is_empty()
            && none.contains(
                "No PR of yours in the last 90 days, so nothing is ticked. Search your repos."
            ),
        "{none}"
    );
    server.stop();
}

#[test]
fn add_counts_the_new_repo_and_refuses_one_already_listed() {
    let w = First::new(&world(true, true, vec![]));
    let server = w.serve();
    let extra = part(
        &server,
        "POST",
        "/setup/add",
        "add=acme%2Fextra&repo=acme%2Fapi&repo=acme%2Fweb",
    )
    .body;
    assert!(
        extra.contains(r#"id="navnote""#) && extra.contains("3 repos"),
        "{extra}"
    );
    let twice = part(
        &server,
        "POST",
        "/setup/add",
        "add=acme%2Fweb&shown=acme%2Fweb",
    )
    .body;
    assert!(
        twice.contains("acme/web is already in the list above.") && ticked(&twice).is_empty(),
        "{twice}"
    );
    let ticked_one = part(
        &server,
        "POST",
        "/setup/add",
        "add=ACME%2Fweb&repo=acme%2Fweb",
    )
    .body;
    assert!(
        ticked_one.contains("ACME/web is already in the list above."),
        "a ticked repo of a search, in other letters: {ticked_one}"
    );
    server.stop();
}

#[test]
fn a_search_that_finds_nothing_says_so() {
    let w = First::new(&world(true, true, vec![]));
    let server = w.serve();
    let said = "No repo of yours has";
    let nothing = part(&server, "GET", "/setup/search?q=zzz", "").body;
    assert!(nothing.contains(said), "{nothing}");
    for found in ["/setup/search?q=web", "/setup/search?q="] {
        let body = part(&server, "GET", found, "").body;
        assert!(!body.contains(said), "{found}: {body}");
    }
    server.stop();
}

#[test]
fn start_watching_saves_installs_checks_and_ends_with_what_can_wait() {
    let w = First::new(&world(true, true, vec![]));
    w.s.install("fake-tty", "claude");
    let own =
        w.s.home()
            .join(".claude")
            .join("skills")
            .join("write-ticket");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("SKILL.md"), "mine\n").unwrap();
    let server = w.serve();
    let body = "repo=acme%2Fapi&repo=acme%2Fweb&repo=acme%2Fpayments&review=on";
    let summary = part(&server, "POST", "/setup/summary", body).body;
    assert!(
        summary.contains("3 repos · checks every 1 min · notifications on"),
        "{summary}"
    );
    let end = part(&server, "POST", "/setup/start", body);
    assert_eq!(end.code, 200, "{}", end.body);
    for text in [
        "Watching 3 repos",
        "The first check passed",
        "Settings saved",
        "GitHub login OK (octo-reviewer)",
        "Repos readable",
        "The watcher started",
        "Review skills installed",
        "First check OK: 3 repos, 7 open PRs",
        "Later, when you want them",
        "/settings/jira",
        "/settings/usage",
        "/settings/claude",
        "/settings/updates",
        "Open the dashboard",
    ] {
        assert!(end.body.contains(text), "{text}: {}", end.body);
    }
    let config: Value =
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    assert_eq!(config["me"], "octo-reviewer");
    assert_eq!(config["github_host"], "github.com");
    assert_eq!(config["auto_review"]["on"], true);
    let repos: Vec<&str> = config["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["repo"].as_str().unwrap())
        .collect();
    assert_eq!(repos, ["acme/api", "acme/web", "acme/payments"]);
    assert!(w.s.state().join("config.json.bak").is_file());
    assert_eq!(
        fs::read_to_string(own.join("SKILL.md")).unwrap(),
        "mine\n",
        "a write-ticket of yours stays yours"
    );
    assert!(w
        .s
        .home()
        .join(".claude")
        .join("skills")
        .join("prw-pr-review")
        .exists());

    // a re-run shows the saved repos ticked and the switch as saved
    let again = page(&server, "/setup").body;
    assert!(
        again.contains(r#"id="screen-repos""#)
            && ticked(&again).len() == 3
            && again.contains(r#"name="review" checked"#),
        "{again}"
    );
    server.stop();
}

#[test]
fn a_repo_that_fails_the_first_check_is_named_and_back_keeps_the_ticks() {
    let broken = vec![
        json!({"args": ["api", "repos/acme/web/pulls?state=open&per_page=100"], "stderr": "boom", "code": 1}),
    ];
    let w = First::new(&world(true, true, broken));
    let server = w.serve();
    let end = part(
        &server,
        "POST",
        "/setup/start",
        "repo=acme%2Fapi&repo=acme%2Fweb",
    );
    assert!(
        end.body.contains("acme/web") && end.body.contains("boom"),
        "{}",
        end.body
    );
    assert!(!end.body.contains("The first check passed"), "{}", end.body);
    assert!(end.body.contains("Back"), "{}", end.body);
    server.stop();

    // a repo gh cannot read stops before anything is written
    let w = First::new(&world(true, true, vec![]));
    let server = w.serve();
    let end = part(&server, "POST", "/setup/start", "repo=acme%2Fghost");
    assert!(
        end.body.contains("Could not resolve to a Repository"),
        "{}",
        end.body
    );
    assert!(!w.s.state().join("config.json").exists());
    server.stop();
}

#[test]
fn a_team_preset_ticks_its_repos_and_the_old_setup_addresses_are_gone() {
    let w = First::new(&world(true, true, vec![]));
    let presets = w.s.root().join("presets");
    fs::create_dir_all(&presets).unwrap();
    fs::write(
        presets.join("default-presets.json"),
        json!({"org": "acme", "host": "github.com", "presets": [{"title": "Core", "jira_team": "CORE", "repos": [{"repo": "acme/extra", "name": "extra", "blocker": true, "auto_review": true, "evidence": "the team owns it"}], "check_interval": 120}]}).to_string(),
    )
    .unwrap();
    let pages = w.s.root().join("install").join("dashboard");
    fs::create_dir_all(&pages).unwrap();
    fs::write(pages.join("index.html"), "<html></html>").unwrap();
    fs::create_dir_all(w.s.root().join("install").join("presets")).unwrap();
    fs::copy(
        presets.join("default-presets.json"),
        w.s.root()
            .join("install")
            .join("presets")
            .join("default-presets.json"),
    )
    .unwrap();
    let page_dir = pages.to_string_lossy().into_owned();
    let mut env: Vec<(&str, &str)> = w
        .env
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    env.push(("PRW_PAGE_DIR", &page_dir));
    let server = Server::start(&w.s, &env);
    let two = page(&server, "/setup").body;
    assert!(two.contains("Your team") && two.contains("Core"), "{two}");
    // The grey lines of screen 2 sit behind a "?" with the words unchanged; no grey hint is left beside them.
    assert!(
        two.contains(r#"<span class="tip">Use it ticks the team's repos and fills in its hours and how often it checks."#)
            && two.contains(r#"<span class="tip">Claude reviews new PRs and pushes in these repos by itself"#)
            && !two.contains("class=\"hint\">Use it"),
        "{two}"
    );
    let used = part(&server, "POST", "/setup/team", "team=Core&repo=acme%2Fapi").body;
    assert!(
        ticked(&used).contains(&"acme/extra".to_string())
            && ticked(&used).contains(&"acme/api".to_string()),
        "{used}"
    );
    let end = part(
        &server,
        "POST",
        "/setup/start",
        "repo=acme%2Fapi&repo=acme%2Fextra&preset=Core",
    );
    assert!(
        end.body.contains("Watching 2 repos") || end.body.contains("acme/extra"),
        "{}",
        end.body
    );
    let config: Value =
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    assert_eq!(config["check_interval"], 120, "the preset's interval");

    // the setup's old addresses: state is gone, the rest answer as before
    for gone in [
        "state", "fix", "login", "readable", "jira", "install", "progress", "import",
    ] {
        let reply = if gone == "state" || gone == "progress" {
            server.api("GET", &format!("/api/setup/{gone}"), &json!({}))
        } else {
            server.api("POST", &format!("/api/setup/{gone}"), &json!({}))
        };
        assert_eq!(reply.code, 404, "{gone}: {}", reply.body);
    }
    assert_eq!(
        server
            .api("POST", "/api/setup/uninstall", &json!({"preview": true}))
            .code,
        200
    );
    server.stop();
}

#[test]
fn the_setup_pages_come_from_the_packed_copy_too() {
    let w = First::new(&world(true, true, vec![]));
    let mut env: Vec<(&str, &str)> = w
        .env
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    env.push(("PRW_TEMPLATES", "embedded"));
    let server = Server::start(&w.s, &env);
    let two = page(&server, "/setup");
    assert!(
        two.body.contains(r#"id="screen-repos""#) && !two.body.contains("tower-livereload"),
        "{}",
        two.body
    );
    assert_eq!(page(&server, "/setup/before").code, 200);
    server.stop();
}

#[test]
fn start_watching_again_keeps_groups_rules_reference_repos_and_a_ticked_repos_own_settings() {
    let w = First::new(&world(true, true, vec![]));
    w.s.install("fake-tty", "claude");
    let reference = w.s.home().join("arch");
    fs::create_dir_all(&reference).unwrap();
    let before = json!({
        "me": "octo-reviewer",
        "groups": {"mobile": ["bo", "bea"]},
        "rules": [{"repo": "web", "review_level": "none"}],
        "reference_repos": [reference.to_string_lossy()],
        "repos": [
            {"repo": "acme/api", "name": "gateway", "auto_review": false, "review_level": "comments",
             "auto_approve": true, "suggest_conflicts": false, "investigate_checks": true,
             "auto_rebase": {"check": "make test"}},
            {"repo": "acme/gone", "name": "gone"}
        ],
    });
    w.s.config(&before.to_string());
    let server = w.serve();
    let body = "repo=acme%2Fapi&repo=acme%2Fweb&review=on";
    let end = part(&server, "POST", "/setup/start", body);
    assert_eq!(end.code, 200, "{}", end.body);
    let config: Value =
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    for key in ["groups", "rules", "reference_repos"] {
        assert_eq!(config[key], before[key], "{key}");
    }
    assert_eq!(
        config["repos"][0], before["repos"][0],
        "a ticked repo keeps its own"
    );
    assert_eq!(config["repos"][1]["repo"], "acme/web");
    assert_eq!(
        config["repos"].as_array().unwrap().len(),
        2,
        "an unticked repo goes"
    );
    server.stop();
}
