use crate::common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use common::ghworld::{mine, node, open_prs_with};
use common::gitworld::BRANCH;
use common::server::Server;
use common::switchworld::{old_settings, write, Old, LABEL, VERSION};
use common::PRW;
use serde_json::{json, Value};

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_merge": {"on": true}}"#;

fn old_state(old: &Old) {
    let state = |name: &str, text: Value| write(&old.state(name), &text.to_string());
    state(
        "waits.json",
        json!({"ORD-5": {"who": "Lena", "what": "which orders count as gifts?", "link": "", "by": "you",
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

fn github(old: &Old) {
    let (_, mut yours) = mine(167, ("h167", BRANCH, "main"), "clean");
    yours["reviews"] = json!({"nodes": [
        {"author": {"login": "ann"}, "state": "APPROVED", "commit": {"oid": "h167"}}]});
    yours["reviewDecision"] = json!("APPROVED");
    let mut theirs = node(
        170,
        "ann",
        "ORD-9 Their thing",
        &json!({"headRefOid": "h170"}),
    );
    theirs["reviews"] = json!({"nodes": [
        {"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h170"}}]});
    open_prs_with(
        &old.s,
        &[(167, yours), (170, theirs)],
        vec![json!({"call": "PUT repos/acme/orders/pulls/167/merge", "body": {}})],
    );
}

fn snapshot(old: &Old) -> BTreeMap<String, String> {
    fn walk(root: &Path, at: &Path, found: &mut BTreeMap<String, String>) {
        for entry in fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let slash = prw_types::hostpath::HostPath::to_slashes(&name);
            if slash.starts_with("state/logs") || slash.starts_with("state/pr-watch.db") {
                continue;
            }
            let kind = entry.file_type().unwrap();
            if prw_core::sessionskills::SessionSkills::is_link(&path) {
                let to = prw_core::sessionskills::SessionSkills::link_target(&path)
                    .unwrap()
                    .unwrap();
                found.insert(name, format!("-> {}", to.display()));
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
    old.db()
        .rx()
        .query_map(sql, [], |row| row.get::<_, String>(0))
        .unwrap()
}

fn merges(old: &Old) -> usize {
    old.s
        .github_seen()
        .iter()
        .filter(|call| call.starts_with("PUT repos/acme/orders/pulls/") && call.contains("/merge "))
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
    let target = prw_core::sessionskills::SessionSkills::link_target(&link)
        .unwrap()
        .expect("pr-fix skill link");
    assert!(
        prw_core::sessionskills::SessionSkills::same_path(
            &target,
            &old.state("skills").join("pr-fix")
        ),
        "{} vs {}",
        target.display(),
        old.state("skills").join("pr-fix").display()
    );

    let settings = old.settings();
    let prw = prw_types::hostpath::HostPath::canonical(Path::new(PRW))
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
    let reviews =
        Path::new(&prw).with_file_name(format!("pr-watch{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(
        allow,
        [
            "Bash(launchctl:*)",
            "Bash(ls:*)",
            &format!("Bash({}:*)", reviews.display()),
            &format!("Bash({prw}:*)")
        ]
    );

    assert_eq!(old.memory("switch-version").as_deref(), Some(VERSION));
    let time = old.memory("switch-time").expect("switch-time");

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

    github(&old);
    let check = old.s.prw(&["check", "--once"]);
    assert_eq!(check.code, 0, "{}", check.err);
    let states = names(
        &old,
        "SELECT key || ' ' || state FROM states WHERE tbl = 'pr' ORDER BY key",
    );
    assert_eq!(
        states,
        [
            "orders#167 waits_for_approval",
            "orders#170 waits_for_approval"
        ]
    );
    assert_eq!(
        old.db()
            .rx()
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(merges(&old), 0, "{:?}", old.s.github_seen());
    let cards = old.s.prw(&["cards", "--json"]).json();
    assert_eq!(cards["cards"][0]["merge"]["text"], "held: waits for Lena");
    let items_after = names(
        &old,
        "SELECT substr(key, 12) || ' ' || state FROM states WHERE tbl = 'item' ORDER BY key",
    );
    assert_eq!(items_after, items, "a final mark stays final");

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

    Server::start(&old.s, &old.env()).stop();
    assert_eq!(old.calls("launchctl.log").len(), 1, "no plist, no bootout");
    write(&plist, "<plist/>\n");
    Server::start(&old.s, &old.env()).stop();
    assert!(!plist.exists());
    assert_eq!(old.calls("launchctl.log").len(), 2);
    assert_eq!(old.memory("switch-time").as_deref(), Some(time.as_str()));
}

mod switch_app {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn repo() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn read(path: &str) -> String {
        fs::read_to_string(repo().join(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
    }

    #[test]
    fn the_app_is_prw_itself_and_names_no_python() {
        let build = read("bin/build-app.sh");
        assert!(
            build.contains(r#"cp "$WORK/pr-watch-app" "$APP/Contents/MacOS/$EXECUTABLE""#),
            "the bundle's program is not pr-watch-app"
        );
        assert!(!build.contains("swiftc"), "the build still compiles Swift");
        let plist = read("crates/window/assets/Info.plist.template");
        assert!(
            plist.contains("<key>CFBundleExecutable</key><string>__EXECUTABLE__</string>"),
            "the bundle does not start its executable"
        );
        assert!(
            plist.contains("<key>LSUIElement</key><false/>"),
            "a Dock click on a running app reaches it only with a regular activation policy"
        );
        let app = read("crates/app/src/appshell.rs");
        for python in ["python3", "pr-watch-ctl.sh", "prwatch.py", "server.py"] {
            assert!(!app.contains(python), "the app still names {python}");
        }
        for arguments in ["runtime.shutdown(", "Target(&bundle).app(mode, state_dir)"] {
            assert!(app.contains(arguments), "the app does not run {arguments}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_old_sessions_hook_still_answers_through_bin_prw() {
        use std::io::Write as _;
        use std::process::Stdio;

        let build = read("bin/build-app.sh");
        assert!(
            build.contains(r#"ln -sf ticket-workflow "$RES/bin/prw""#),
            "the app no longer keeps bin/prw for the sessions started before the update"
        );
        let (s, folder) = crate::common::guardworld::world();
        let old_bin = s.root().join("old-bin");
        fs::create_dir_all(&old_bin).unwrap();
        std::os::unix::fs::symlink(crate::common::PRW, old_bin.join("prw")).unwrap();
        let limits = crate::common::guardworld::limits("build", &folder, &[]);
        let call = serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder});

        let mut hook = s
            .command(&old_bin.join("prw"))
            .args(["guard", &limits])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the old hook runs");
        hook.stdin
            .take()
            .unwrap()
            .write_all(call.to_string().as_bytes())
            .unwrap();
        let said = hook.wait_with_output().unwrap();

        assert_eq!(
            said.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&said.stderr)
        );
    }

    fn files_checked_after_the_build(script: &str) -> BTreeSet<String> {
        let (_, list) = script
            .split_once("for f in ")
            .expect("the loop over the files");
        let (list, _) = list.split_once("; do").expect("the end of its list");
        list.split('"')
            .skip(1)
            .step_by(2)
            .map(String::from)
            .collect()
    }

    #[test]
    fn the_release_uploads_each_tool_the_build_makes() {
        assert!(
            read("bin/build-app.sh").contains("for tool in pr-watch ticket-workflow; do"),
            "the build no longer makes one file per tool"
        );
        let release = read("bin/release.sh");
        let (_, build) = release.split_once("\nbuild() {").expect("build()");
        let mut wanted = files_checked_after_the_build(build);
        assert_eq!(wanted.len(), 16, "{wanted:?}");
        for tool in ["pr-watch", "ticket-workflow"] {
            assert!(wanted.contains(&format!("{tool}-$VERSION")), "{wanted:?}");
            wanted.insert(format!("{tool}-$VERSION.dSYM.zip"));
        }
        let workflow = read(".github/workflows/release-build.yml");
        let (_, pack) = workflow.split_once("\n  pack:\n").expect("the pack job");
        assert_eq!(files_checked_after_the_build(pack), wanted);
    }

    #[test]
    fn the_cargo_call_remaps_the_folders_of_the_computer() {
        let build = read("bin/build-app.sh");
        let start = build.find("compile_prw() {").expect("the build function");
        let body = &build[start..start + build[start..].find("\n}\n").expect("its end")];
        for (folder, shown) in [
            ("$REPO_DIR", "/pr-watch"),
            ("${CARGO_HOME:-$HOME/.cargo}", "/cargo"),
            ("${RUSTUP_HOME:-$HOME/.rustup}", "/rustup"),
        ] {
            let remap = format!("--remap-path-prefix={folder}={shown}");
            assert!(body.contains(&remap), "the cargo call does not set {remap}");
        }
        assert_eq!(
            body.matches("\"$cargo\" build").count(),
            1,
            "every edition builds through the one cargo call that has the remaps"
        );
    }

    #[cfg(target_os = "macos")]
    struct Build {
        s: testkit::Sandbox,
        out: PathBuf,
        flags: PathBuf,
        args: PathBuf,
    }

    #[cfg(target_os = "macos")]
    impl Build {
        fn new() -> Build {
            let s = testkit::Sandbox::without_db(crate::common::PRW);
            let source = s.root().join("program.rs");
            fs::write(&source, "fn main() {}").unwrap();
            let compiled = Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
                .arg(&source)
                .args(["-C", "strip=symbols"])
                .arg("-o")
                .arg(s.root().join("program"))
                .status()
                .expect("rustc runs");
            assert!(
                compiled.success(),
                "a program to stand in for the built ones"
            );
            let stand_in = s.root().join("cargo");
            fs::write(
                &stand_in,
                r#"#!/bin/bash
printf '%s\n%s' "$RUSTFLAGS" "$CFLAGS" > "$FLAGS_FILE"
printf '%s' "$*" > "$ARGS_FILE"
while [ $# -gt 0 ]; do [ "$1" = --target ] && triple=$2; shift; done
release="$CARGO_TARGET_DIR/$triple/release"
mkdir -p "$release"
for name in pr-watch-app pr-watch ticket-workflow pr-watch-session; do
  cp "$PROGRAM" "$release/$name"
  mkdir -p "$release/$name.dSYM/Contents/Resources/DWARF"
  echo "clean symbols" > "$release/$name.dSYM/Contents/Resources/DWARF/$name"
  mkdir -p "$release/$name.dSYM/Contents/Resources/Relocations/aarch64"
  echo "binary-path: '$HOME/target/release/deps/$name'" > "$release/$name.dSYM/Contents/Resources/Relocations/aarch64/$name.yml"
done
case "$LEAK_INTO" in
  binary) echo "$LEAK" >> "$release/ticket-workflow" ;;
  symbols) echo "$LEAK" >> "$release/pr-watch.dSYM/Contents/Resources/DWARF/pr-watch" ;;
esac
"#,
            )
            .unwrap();
            fs::set_permissions(
                &stand_in,
                std::os::unix::fs::PermissionsExt::from_mode(0o755),
            )
            .unwrap();
            Build {
                out: s.root().join("dist"),
                flags: s.root().join("flags"),
                args: s.root().join("args"),
                s,
            }
        }

        fn run(&self, edition: &[&str], leak_into: &str, leak: &str) -> std::process::Output {
            self.s
                .command(Path::new("bash"))
                .arg(repo().join("bin/build-app.sh"))
                .args(edition)
                .args([
                    "--version",
                    "v9.9.9",
                    "--no-dmg",
                    "--arch",
                    "arm64",
                    "--out",
                ])
                .arg(&self.out)
                .env("CARGO", self.s.root().join("cargo"))
                .env("CARGO_TARGET_DIR", self.s.root().join("target"))
                .env("FLAGS_FILE", &self.flags)
                .env("ARGS_FILE", &self.args)
                .env_remove("CARGO_HOME")
                .env_remove("RUSTUP_HOME")
                .env("PROGRAM", self.s.root().join("program"))
                .env("LEAK_INTO", leak_into)
                .env("LEAK", leak)
                .output()
                .expect("build-app.sh runs")
        }

        fn home_path(&self) -> String {
            format!("{}/.cargo/registry/src/x/y.rs", self.s.home().display())
        }
    }

    #[cfg(target_os = "macos")]
    fn said(run: &std::process::Output) -> String {
        String::from_utf8_lossy(&run.stderr).into_owned()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn each_edition_builds_with_the_remaps_of_this_checkout() {
        let checkout = prw_types::hostpath::HostPath::canonical(&repo()).unwrap();
        for edition in [vec![], vec!["--plus"], vec!["--dev"]] {
            let build = Build::new();
            let run = build.run(&edition, "", "");
            assert!(run.status.success(), "{edition:?}: {}", said(&run));
            let flags = fs::read_to_string(&build.flags).unwrap();
            for remap in [
                format!("--remap-path-prefix={}=/pr-watch", checkout.display()),
                format!(
                    "--remap-path-prefix={}/.cargo=/cargo",
                    build.s.home().display()
                ),
                format!(
                    "--remap-path-prefix={}/.rustup=/rustup",
                    build.s.home().display()
                ),
                format!("-ffile-prefix-map={}=/pr-watch", checkout.display()),
                format!(
                    "-ffile-prefix-map={}/.cargo=/cargo",
                    build.s.home().display()
                ),
            ] {
                assert!(flags.contains(&remap), "{edition:?}: {flags} lacks {remap}");
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn default_build_is_reviews_only_and_plus_builds_pr_watch_plus() {
        let base = Build::new();
        let run = base.run(&[], "", "");
        assert!(run.status.success(), "{}", said(&run));
        let args = fs::read_to_string(&base.args).unwrap();
        assert!(
            args.contains("--no-default-features"),
            "default build should pass --no-default-features: {args}"
        );
        assert!(base.out.join("PR Watch.app").exists());

        let plus = Build::new();
        let run = plus.run(&["--plus"], "", "");
        assert!(run.status.success(), "{}", said(&run));
        let args = fs::read_to_string(&plus.args).unwrap();
        assert!(
            !args.contains("--no-default-features") && !args.contains("--features dev"),
            "--plus build should use default plus features: {args}"
        );
        assert!(plus.out.join("PR Watch Plus.app").exists());

        let dev = Build::new();
        let run = dev.run(&["--dev"], "", "");
        assert!(run.status.success(), "{}", said(&run));
        let args = fs::read_to_string(&dev.args).unwrap();
        assert!(
            args.contains("--features dev"),
            "--dev build should pass --features dev: {args}"
        );
        assert!(dev.out.join("PR Watch (Dev).app").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_program_that_holds_a_home_folder_path_stops_the_build() {
        let build = Build::new();
        let leak = build.home_path();
        let run = build.run(&[], "binary", &leak);
        assert!(!run.status.success(), "the build passed with a path in it");
        let said = said(&run);
        assert!(
            said.contains("ticket-workflow") && said.contains("holds a home folder path"),
            "{said}"
        );
        assert!(
            !build.out.join("PR Watch.app").exists(),
            "an app was packed"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_symbols_folder_that_holds_a_home_folder_path_stops_the_build() {
        let build = Build::new();
        let user = Command::new("id").arg("-un").output().expect("id runs");
        let user = String::from_utf8(user.stdout).unwrap();
        let leak = format!("/Users/{}/.cargo/registry/src/x/y.rs", user.trim());
        let run = build.run(&[], "symbols", &leak);
        assert!(!run.status.success(), "the build passed with a path in it");
        let said = said(&run);
        assert!(
            said.contains("pr-watch.dSYM") && said.contains("holds a home folder path"),
            "{said}"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_sample_path_of_somebody_else_does_not_stop_the_build() {
        let build = Build::new();
        let run = build.run(&[], "symbols", "/Users/nobody/.cargo/registry/src/x/y.rs");
        assert!(run.status.success(), "{}", said(&run));
        assert!(build.out.join("PR Watch.app").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_check_reads_the_app_and_its_symbols_only() {
        let build = Build::new();
        let older = build.out.join("older");
        fs::create_dir_all(&older).unwrap();
        fs::write(older.join("notes.txt"), build.home_path()).unwrap();
        let run = build.run(&[], "", "");
        assert!(run.status.success(), "{}", said(&run));
        assert!(build.out.join("PR Watch.app").exists());
        assert!(build.out.join("pr-watch-v9.9.9.dSYM.zip").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_tar_that_still_writes_when_its_reader_has_left_does_not_stop_the_build() {
        let build = Build::new();
        fs::create_dir_all(build.s.bin()).unwrap();
        let slow = build.s.bin().join("tar");
        fs::write(
            &slow,
            "#!/bin/bash\n/usr/bin/tar \"$@\" || exit\ncase \" $* \" in *' -cf - '*) sleep 0.3; head -c 200000 /dev/zero ;; esac\n",
        )
        .unwrap();
        fs::set_permissions(&slow, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let run = build.run(&[], "", "");
        assert!(run.status.success(), "{}", said(&run));
        let carried = build.out.join("PR Watch.app/Contents/Resources/pr-watch");
        assert!(carried.join("CHANGELOG.md").exists());
        assert!(carried.join("skills-prw").is_dir());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_symbols_ship_without_the_relocations_that_name_the_build_folder() {
        let build = Build::new();
        let run = build.run(&[], "", "");
        assert!(run.status.success(), "{}", said(&run));
        let zip = fs::File::open(build.out.join("pr-watch-v9.9.9.dSYM.zip")).unwrap();
        let mut archive = zip::ZipArchive::new(zip).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|at| archive.by_index(at).unwrap().name().unwrap().to_string())
            .collect();
        assert!(
            names
                .iter()
                .any(|name| name.contains("Resources/DWARF/pr-watch")),
            "{names:?}"
        );
        assert!(
            names.iter().all(|name| !name.contains("Relocations")),
            "{names:?}"
        );
    }

    fn bash() -> PathBuf {
        #[cfg(windows)]
        {
            for candidate in [
                Path::new(r"C:\Program Files\Git\bin\bash.exe"),
                Path::new(r"C:\Program Files\Git\usr\bin\bash.exe"),
            ] {
                if candidate.is_file() {
                    return candidate.to_path_buf();
                }
            }
        }
        PathBuf::from("bash")
    }

    fn release_list() -> String {
        let listed = Command::new(bash())
            .arg("bin/build-app.sh")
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
    fn the_app_carries_both_licence_files() {
        let files = release_list();
        let files: Vec<&str> = files.lines().collect();
        for licence in ["LICENSE-MIT", "LICENSE-APACHE"] {
            assert!(files.contains(&licence), "the app would lack {licence}");
        }
    }

    #[test]
    fn the_app_the_script_builds_holds_no_script() {
        let files = release_list();
        let files: Vec<&str> = files.lines().collect();
        let scripts: Vec<&&str> = files
            .iter()
            .filter(|file| {
                std::path::Path::new(file)
                    .extension()
                    .is_some_and(|e| e == "sh" || e == "py")
            })
            .collect();
        assert!(
            scripts.is_empty(),
            "the app would carry scripts: {scripts:?}"
        );
        for needed in ["skills-prw/prw-pr-review/SKILL.md", "CHANGELOG.md"] {
            assert!(files.contains(&needed), "the app would lack {needed}");
        }
        assert!(
            files.iter().any(|file| file.starts_with("changelog/v1.")),
            "the app would carry no release file of changelog/"
        );
        for gone in [
            "bin/prwatch.py",
            "dashboard/server.py",
            "install.sh",
            "launchd/pr-watch.plist.template",
        ] {
            assert!(!files.contains(&gone), "the app would still carry {gone}");
        }
        let page: Vec<&&str> = files
            .iter()
            .filter(|file| file.starts_with("dashboard/"))
            .collect();
        assert!(
            page.is_empty(),
            "the app would carry the web page: {page:?}"
        );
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
    const SWITCHED: &str = "2026-10-20T10:00:00Z";
    const UPDATED: &str = "2026-10-25T10:00:00Z";
    const SWITCHED_SECS: u64 = 1_792_490_400;
    const DAY: u64 = 86_400;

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
    const PRW_OWN: &str = "refs.json";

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
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            old.s.root().join("PR Watch.app"),
            old.state("skills/.pr-watch"),
        )
        .unwrap();
        #[cfg(not(unix))]
        write(&old.state("skills/.pr-watch"), "old\n");
    }

    fn set_time(path: &Path, secs: u64) {
        let file = fs::OpenOptions::new().write(true).open(path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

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

    fn old_and_yours(old: &Old) -> BTreeSet<String> {
        listing(&old.state(""))
            .into_iter()
            .filter(|rel| {
                !["logs", "pr-watch.db", "serve.", "app.lock"]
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

    fn serve(old: &Old, version: &str, now: &str, until_done: bool) {
        let env = env_at(old, version, now);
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
        std::thread::sleep(Duration::from_millis(600));
        server.stop();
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
        assert_eq!(old_files_lines(&old), Vec::<String>::new());
        fs::remove_file(old.state("logs/actions.log")).unwrap();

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

        for (path, _) in STAYS {
            assert!(exists(&old.state(path)), "{path} was deleted");
        }
        assert_eq!(fs::read(old.state("config.json")).unwrap(), config);
        assert_eq!(fs::read(old.state("config.json.bak")).unwrap(), bak);
        assert!(exists(&old.home(".config/jira/token")));
        assert!(exists(&old.home(".config/jira/own-comments")));
        assert!(exists(&clone.join("a.txt")), "the clone");
        assert!(exists(&old.state("pr-watch.db")));

        assert!(!exists(&old.state("checkouts/.dev/clean")));
        assert!(exists(&old.state("checkouts/.passes/changed/a.txt")));
        assert!(exists(&old.state("checkouts/.private/unpushed/b.txt")));
        let listed = git(&old.s, &clone, &["worktree", "list"]);
        assert!(!listed.contains(".dev/clean"), "{listed}");
        assert!(
            listed.contains(".passes/changed") && listed.contains(".private/unpushed"),
            "{listed}"
        );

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
}
