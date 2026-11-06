//! Parity check, part 2 (dev/specs/rust-parity.md): more unsure lines of the loop group: the reference repos, the state folder, updates and skill edits.
use crate::common;

use common::{wait, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

use super::parity_loop::{get, lines, open_errors, serve, CONFIG};

fn refs_config(folder: &std::path::Path) -> String {
    json!({"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
        "reference_repos": [folder]})
    .to_string()
}

#[test]
fn a_failed_reference_fetch_is_in_the_errors_panel_and_its_recovery_is_told() {
    let s = Sandbox::new(PRW);
    let remote = common::gitworld::remote(&s);
    let gone = s.home().join("gone");
    s.config(&refs_config(&gone));
    let server = serve(&s, &[]);
    server.api("POST", "/api/refs/fetch", &json!({}));
    let kept = std::fs::read_to_string(s.state().join("refs.json")).unwrap_or_default();
    assert!(
        kept.contains("folder not found"),
        "the fetch failed and is recorded: {kept}"
    );
    let errors = open_errors(&s);
    assert_eq!(
        errors.len(),
        1,
        "the failure is in the Errors panel: {errors:?}"
    );
    s.config(&refs_config(&remote.teammate));
    server.api("POST", "/api/refs/fetch", &json!({}));
    assert!(
        open_errors(&s).is_empty(),
        "it works again, so the record closes"
    );
}

#[test]
fn two_syncs_of_the_reference_repos_never_run_at_once() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new(PRW);
    let remote = common::gitworld::remote(&s);
    s.config(&refs_config(&remote.teammate));
    let trace = s.home().join("git-trace.log");
    let script = format!("#!/bin/sh\necho \"start $1\" >> {t}\nsleep 0.2\n/usr/bin/git \"$@\"\ncode=$?\necho \"end $1\" >> {t}\nexit $code\n", t = trace.display());
    let wrapper = s.bin().join("git");
    std::fs::write(&wrapper, script).unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let server = serve(&s, &[]);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| server.api("POST", "/api/refs/fetch", &json!({})));
        }
    });
    let (mut open, mut most) = (0, 0);
    // the git commands of the sync only: the program's own (its version, its remote) are not its
    for line in lines(trace).iter().filter(|line| {
        ["rev-parse", "ls-remote", "fetch"]
            .iter()
            .any(|word| line.ends_with(word))
    }) {
        open += if line.starts_with("start") { 1 } else { -1 };
        most = most.max(open);
    }
    assert_eq!(most, 1, "git commands of two syncs ran side by side");
}

/// The files under `dir`, relative, with "/" between folders.
fn files_under(dir: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(path) = todo.pop() {
        for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
            let file = entry.path();
            if file.is_dir() {
                todo.push(file);
            } else {
                found.push(
                    file.strip_prefix(dir)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    found.sort();
    found
}

/// `pattern` with `*` for any run of characters.
fn wild(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == text,
        Some((head, rest)) => text
            .strip_prefix(head)
            .is_some_and(|tail| (0..=tail.len()).any(|at| wild(rest, &tail[at..]))),
    }
}

/// True when a row of `prw paths` (`<name>` is any text; "a, b" is two paths; a trailing "/" is a folder) names `file`.
fn listed(row: &str, file: &str) -> bool {
    row.split(", ").any(|path| {
        let (folder, path) = (path.ends_with('/'), path.trim_end_matches('/'));
        let (mut wanted, mut have) = (path.split('/'), file.split('/'));
        let pattern = |part: &str| {
            part.split('<')
                .map(|piece| piece.split_once('>').map_or(piece, |(_, after)| after))
                .collect::<Vec<_>>()
                .join("*")
        };
        let same = wanted
            .by_ref()
            .all(|part| have.next().is_some_and(|name| wild(&pattern(part), name)));
        same && (folder || have.next().is_none())
    })
}

#[test]
fn every_path_prw_leaves_in_the_state_folder_is_in_the_table() {
    use common::chatworld::{open, serve_at};
    use common::ticketworld::{post, setup, ticket, T0};
    let (w, _jira) = setup(&[ticket("API-5121", "Add the void flag to orders")]);
    let server = serve_at(&w, "tab", T0);
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": "API-5121"}))["ok"],
        true
    );
    open(&server, "Ticket", json!({"key": "API-5121"}));
    assert!(wait(|| w.sessions().len() >= 2));
    server.stop();
    let table = w.s.prw(&["paths", "--json"]).json();
    let rows: Vec<String> = table["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["path"].as_str().unwrap().to_string())
        .collect();
    let missing: Vec<String> = files_under(&w.s.state())
        .into_iter()
        .filter(|file| !rows.iter().any(|row| listed(row, file)))
        .collect();
    assert!(missing.is_empty(), "paths the table lacks: {missing:?}");
}

fn releases(tags: &[&str]) -> String {
    // an update is a release with its app archive and the archive's checksum attached
    let asset =
        |name: String| json!({"name": name, "browser_download_url": "https://example.test/a"});
    let entry = |tag: &&str| {
        json!({"tag_name": tag, "draft": false, "prerelease": false, "published_at": "2026-10-30T10:00:00Z",
        "body": "### News", "html_url": format!("https://example.test/{tag}"),
        "assets": [asset(format!("PR-Watch-{tag}.zip")), asset(format!("PR-Watch-{tag}.zip.sha256"))]})
    };
    let list: Vec<Value> = tags.iter().map(entry).collect();
    json!({"answers": [{"args": ["api", "repos/acme/pr-watch/releases?per_page=30"], "stdout": json!(list).to_string()}]}).to_string()
}

#[test]
fn a_release_published_minutes_after_the_last_look_is_found_by_a_quick_look() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let app = s
        .root()
        .join("Apps/PR Watch.app/Contents/Resources/pr-watch");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("VERSION"), "v1.0.0").unwrap();
    std::fs::write(app.join("UPSTREAM"), "github.com/acme/pr-watch").unwrap();
    std::fs::write(
        app.join("CHANGELOG.md"),
        "# Changelog\n\n## v1.0.0 · 2026-10-20\n\n### The first\n\n- **Added** It starts.\n",
    )
    .unwrap();
    s.world(&releases(&["v1.0.0"]));
    let place = app.to_string_lossy().into_owned();
    let server = serve(
        &s,
        &[
            ("PRW_RELEASE_DIR", place.as_str()),
            ("PRW_UPDATE_TICK", "on"),
            // five minutes of the quick look take 2.5 s
            ("PRW_TIME_SCALE", "120"),
        ],
    );
    let looks = |s: &Sandbox| {
        s.gh_calls()
            .iter()
            .filter(|call| call.iter().any(|word| word.contains("releases")))
            .count()
    };
    assert!(wait(|| looks(&s) >= 1), "a look at the start");
    s.world(&releases(&["v1.1.0", "v1.0.0"]));
    let found = || get(&server, "/api/status")["update"]["newVersion"] == "v1.1.0";
    assert!(
        wait(found),
        "the quick look found it: {}",
        get(&server, "/api/status")["update"]
    );
}

pub(crate) fn git_in(dir: &std::path::Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_AUTHOR_NAME", "A")
        .env("GIT_AUTHOR_EMAIL", "a@example.test")
        .env("GIT_COMMITTER_NAME", "A")
        .env("GIT_COMMITTER_EMAIL", "a@example.test")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_checkout_keeps_a_copy_of_the_skill_files_you_edited_before_the_release_replaces_them() {
    let s = Sandbox::new(PRW);
    let remote = testkit::git_remote(s.root());
    let seed = s.root().join("seed");
    let skill = |dir: &std::path::Path, text: &str| {
        std::fs::create_dir_all(dir.join("skills/pr-fix")).unwrap();
        std::fs::write(dir.join("skills/pr-fix/SKILL.md"), text).unwrap();
    };
    std::fs::create_dir_all(&seed).unwrap();
    git_in(&seed, &["init", "--quiet", "-b", "main"]);
    git_in(
        &seed,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    let log = "# Changelog\n\n## v1.0.0 · 2026-10-20\n\n### The first\n\n- **Added** It starts.\n";
    std::fs::write(seed.join("CHANGELOG.md"), log).unwrap();
    skill(&seed, "release one\n");
    git_in(&seed, &["add", "."]);
    git_in(&seed, &["commit", "--quiet", "-m", "first"]);
    git_in(&seed, &["tag", "v1.0.0"]);
    git_in(&seed, &["push", "--quiet", "origin", "main", "--tags"]);
    let copy = s.root().join("copy");
    git_in(
        s.root(),
        &[
            "clone",
            "--quiet",
            remote.to_str().unwrap(),
            copy.to_str().unwrap(),
        ],
    );
    skill(&seed, "release two\n");
    std::fs::write(
        seed.join("CHANGELOG.md"),
        format!(
            "# Changelog\n\n## v1.1.0 · 2026-10-30\n\n### More\n\n- **Added** More.\n\n{}",
            &log[13..]
        ),
    )
    .unwrap();
    git_in(&seed, &["commit", "--quiet", "-am", "second"]);
    git_in(&seed, &["tag", "v1.1.0"]);
    git_in(&seed, &["push", "--quiet", "origin", "main", "--tags"]);
    skill(&copy, "my own words\n");

    let place = copy.to_string_lossy().into_owned();
    let env = [("PRW_RELEASE_DIR", place.as_str())];
    s.prw_with(&env, "", &["update", "check", "--json"]);
    let done = s.prw_with(&env, "", &["update", "apply", "--json"]).json();
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(
        std::fs::read_to_string(copy.join("skills/pr-fix/SKILL.md")).unwrap(),
        "release two\n"
    );
    let kept = files_under(&s.state().join("skill-edits"));
    assert!(
        kept.iter().any(
            |file| std::fs::read_to_string(s.state().join("skill-edits").join(file))
                .is_ok_and(|text| text == "my own words\n")
        ),
        "{kept:?}"
    );
}
