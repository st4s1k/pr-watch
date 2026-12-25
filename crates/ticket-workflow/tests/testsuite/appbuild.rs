use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(repo().join(path)).unwrap_or_else(|why| panic!("{path}: {why}"))
}

#[test]
fn the_app_is_prw_itself_and_names_no_python() {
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

    let (s, folder) = crate::common::guardworld::world();
    let old_bin = s.root().join("old-bin");
    fs::create_dir_all(&old_bin).unwrap();
    std::os::unix::fs::symlink(crate::common::PRW, old_bin.join("prw")).unwrap();
    let limits = crate::common::guardworld::limits("build", &folder, &[]);
    let call =
        serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}, "cwd": folder});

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

fn release_list() -> Vec<String> {
    prw_bundle::ReleaseFiles::in_repo(&repo())
        .expect("ReleaseFiles::in_repo")
        .paths()
        .to_vec()
}

#[test]
fn the_release_carries_no_ticket_board() {
    let listed = release_list();
    let board: Vec<&String> = listed
        .iter()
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
    for licence in ["LICENSE-MIT", "LICENSE-APACHE"] {
        assert!(
            files.iter().any(|f| f == licence),
            "the app would lack {licence}"
        );
    }
}

#[test]
fn the_app_the_script_builds_holds_no_script() {
    let files = release_list();
    let scripts: Vec<&String> = files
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
        assert!(
            files.iter().any(|f| f == needed),
            "the app would lack {needed}"
        );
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
        assert!(
            !files.iter().any(|f| f == gone),
            "the app would still carry {gone}"
        );
    }
    let page: Vec<&String> = files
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
