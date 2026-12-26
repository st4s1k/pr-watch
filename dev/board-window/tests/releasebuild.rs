use crate::systemtest::no_push_trigger_hits;
use prw_dev::actionsapi::{EndedRun, Job};
use prw_dev::cmds::branchrun::{BranchCalls, BranchWorld};
use prw_dev::cmds::releasebuild::{
    release_build, CloudMark, Order, Outcome, Purpose, ReleaseWorld, BRANCH_PREFIX, CLOUD_MARKER,
};
use prw_dev::ship::pictures::DocsPictures;
use prw_dev::ship::symbols::BUILT;
use prw_dev::Error;
use serde_json::{json, Value};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

const SHA: &str = "a1b2c3d4e5f6a7b8";
const VERSION: &str = "v1.2.3";
const RUN: &str = "https://github.com/st4s1k/pr-watch/actions/runs/901";
const MADE: [&str; 8] = [
    "PR-Watch-v1.2.3.dmg",
    "PR-Watch-v1.2.3.zip",
    "PR-Watch-Plus-v1.2.3.dmg",
    "PR-Watch-Plus-v1.2.3.zip",
    "PR-Watch-Dev-v1.2.3.dmg",
    "PR-Watch-Dev-v1.2.3.zip",
    "pr-watch-v1.2.3",
    "ticket-workflow-v1.2.3",
];
const SYMBOLS: [&str; 2] = [
    "pr-watch-v1.2.3.dSYM.zip",
    "ticket-workflow-v1.2.3.dSYM.zip",
];

fn release_files() -> Vec<(String, String)> {
    let scratch = temp_dir("sums");
    let mut files = Vec::new();
    for name in MADE {
        let text = format!("built {name}");
        fs::write(scratch.join(name), &text).unwrap();
        let sum = DocsPictures::sha256_file(&scratch.join(name)).unwrap();
        files.push((name.to_string(), text));
        files.push((format!("{name}.sha256"), format!("{sum}  {name}\n")));
    }
    for name in SYMBOLS {
        files.push((name.to_string(), "symbols".to_string()));
    }
    files
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("releasebuild-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

enum Table {
    Whole,
    NoArtifact,
    BrokenTar,
    OtherTar,
}

const NAMES: &str = "names from GitHub";

fn symbols_tar(bundle: &str) -> Vec<u8> {
    let dir = temp_dir(&format!("tar-{bundle}"));
    let dwarf = dir.join(bundle).join("Contents/Resources/DWARF");
    fs::create_dir_all(&dwarf).unwrap();
    fs::write(dwarf.join("pr-watch-app"), NAMES).unwrap();
    let out = Command::new("tar")
        .arg("-C")
        .arg(&dir)
        .args(["-cf", "-", bundle])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    out.stdout
}

fn older_table(checkout: &Path) {
    let release = checkout.join(BUILT);
    let deps = release.with_file_name("deps");
    fs::create_dir_all(deps.join("older.dSYM")).unwrap();
    symlink("deps/older.dSYM", release).unwrap();
}

struct Made {
    switch: Result<Option<&'static str>, &'static str>,
    push_error: Option<&'static str>,
    drop_error: Option<&'static str>,
    dispatch_error: Option<&'static str>,
    new_runs: Vec<(&'static str, &'static str)>,
    conclusion: Option<&'static str>,
    ends_after: usize,
    unread_looks: usize,
    looks: usize,
    stop_after: Option<usize>,
    files: Vec<(String, String)>,
    symbols: Table,
    checkout: PathBuf,
    out: PathBuf,
    state: Option<PathBuf>,
    marker_active_during_wait: bool,
    calls: Vec<String>,
    said: Vec<String>,
    clock: u64,
}

fn made(name: &str) -> Made {
    Made {
        switch: Ok(Some("on")),
        push_error: None,
        drop_error: None,
        dispatch_error: None,
        new_runs: vec![("901", SHA)],
        conclusion: Some("success"),
        ends_after: 3,
        unread_looks: 0,
        looks: 0,
        stop_after: None,
        files: release_files(),
        symbols: Table::Whole,
        checkout: temp_dir(&format!("{name}-checkout")),
        out: temp_dir(name),
        state: None,
        marker_active_during_wait: false,
        calls: vec![],
        said: vec![],
        clock: 5_000,
    }
}

impl Made {
    fn run(&mut self, purpose: Purpose) -> Outcome {
        let order = Order {
            version: VERSION.to_string(),
            checkout: self.checkout.clone(),
            folder: self.out.clone(),
            purpose,
        };
        release_build(self, &order)
    }

    fn fails(&mut self) -> String {
        let outcome = self.run(Purpose::Cut);
        assert_eq!(outcome.exit_code(), 1, "{outcome:?}");
        assert_eq!(names_in(&self.out), [""; 0], "{outcome:?}");
        assert_eq!(self.calls.last().unwrap(), "drop release-build/cut");
        outcome.line().to_string()
    }

    fn fetch_symbols(&self, folder: &Path) -> Result<(), Error> {
        if matches!(self.symbols, Table::NoArtifact) {
            return refused(Some("no artifact named app-symbols"));
        }
        fs::create_dir_all(folder).unwrap();
        let mut tar = match self.symbols {
            Table::OtherTar => symbols_tar("other.dSYM"),
            _ => symbols_tar("pr-watch-app.dSYM"),
        };
        if matches!(self.symbols, Table::BrokenTar) {
            let names = tar
                .windows(NAMES.len())
                .position(|at| at == NAMES.as_bytes());
            tar.truncate(names.unwrap() + 1);
        }
        fs::write(folder.join("app-symbols.tar"), &tar).unwrap();
        Ok(())
    }

    fn table(&self) -> PathBuf {
        self.checkout.join(BUILT)
    }

    fn change(&mut self, name: &str, text: Option<&str>) {
        let at = self.files.iter().position(|(n, _)| n == name).unwrap();
        match text {
            Some(text) => self.files[at].1 = text.to_string(),
            None => {
                self.files.remove(at);
            }
        }
    }
}

fn refused(why: Option<&str>) -> Result<(), Error> {
    why.map_or(Ok(()), |why| Err(Error::Failed(why.to_string())))
}

fn ended(conclusion: &str) -> EndedRun {
    let jobs = [
        ("mac-plus", "failure"),
        ("windows", "success"),
        ("mac-dev", "timed_out"),
        ("collect", "skipped"),
    ];
    EndedRun {
        conclusion: conclusion.to_string(),
        jobs: jobs
            .map(|(name, conclusion)| Job {
                id: "7".to_string(),
                name: name.to_string(),
                done: true,
                conclusion: conclusion.to_string(),
                steps: vec![],
            })
            .into(),
    }
}

impl BranchCalls for Made {
    fn head(&mut self) -> Result<String, Error> {
        Ok(SHA.to_string())
    }
    fn push(&mut self, sha: &str, branch: &str) -> Result<(), Error> {
        self.calls.push(format!("push {sha} {branch}"));
        refused(self.push_error)
    }
    fn drop_branch(&mut self, branch: &str) -> Result<(), Error> {
        self.calls.push(format!("drop {branch}"));
        refused(self.drop_error)
    }
    fn dispatch(&mut self, workflow: &str, branch: &str, inputs: &Value) -> Result<(), Error> {
        assert_eq!(workflow, "release-build.yml");
        self.calls.push(format!("dispatch {branch} {inputs}"));
        refused(self.dispatch_error)
    }
    fn runs(&mut self, workflow: &str, commit: &str, _branch: &str) -> Result<Vec<String>, Error> {
        assert_eq!(workflow, "release-build.yml");
        let mut runs = vec![("900", SHA)];
        if self.calls.iter().any(|call| call.starts_with("dispatch")) {
            runs.splice(0..0, self.new_runs.iter().copied());
        }
        Ok(runs
            .into_iter()
            .filter(|(_, sha)| *sha == commit)
            .map(|(id, _)| id.to_string())
            .collect())
    }
    fn ended(&mut self, _run: &str) -> Result<Option<EndedRun>, Error> {
        self.looks += 1;
        if let Some(state) = &self.state {
            if CloudMark::active(state) {
                self.marker_active_during_wait = true;
            }
        }
        if self.looks <= self.unread_looks {
            return Err(Error::Failed("HTTP 502".to_string()));
        }
        Ok(self
            .conclusion
            .filter(|_| self.looks > self.ends_after)
            .map(ended))
    }
    fn cancel(&mut self, run: &str) {
        self.calls.push(format!("cancel {run}"));
    }
    fn stopped(&mut self) -> bool {
        self.stop_after.is_some_and(|looks| self.looks >= looks)
    }
    fn pause(&mut self, seconds: u64) {
        self.clock += seconds;
    }
    fn now(&mut self) -> u64 {
        self.clock
    }
}

impl BranchWorld for Made {
    fn cloud(&mut self) -> &mut dyn BranchCalls {
        self
    }
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
}

impl ReleaseWorld for Made {
    fn switch(&mut self) -> Result<Option<String>, Error> {
        self.switch
            .map(|value| value.map(String::from))
            .map_err(|why| Error::Failed(why.to_string()))
    }
    fn fetch(&mut self, run: &str, artifact: &str, folder: &Path) -> Result<(), Error> {
        self.calls.push(format!("fetch {run} {artifact}"));
        if artifact == "app-symbols" {
            return self.fetch_symbols(folder);
        }
        fs::create_dir_all(folder).unwrap();
        for (name, text) in &self.files {
            fs::write(folder.join(name), text).unwrap();
        }
        Ok(())
    }
    fn mark_cloud(&mut self) -> Option<CloudMark> {
        self.state.as_deref().and_then(CloudMark::hold)
    }
}

#[test]
fn without_the_switch_nothing_is_sent_and_the_line_says_why() {
    for (switch, why) in [
        (Ok(Some("off")), "RELEASE_BUILDS is off, not on"),
        (Ok(None), "RELEASE_BUILDS is not set"),
        (
            Err("HTTP 403"),
            "RELEASE_BUILDS could not be read: HTTP 403",
        ),
    ] {
        let mut w = made("switch");
        w.switch = switch;
        let outcome = w.run(Purpose::Cut);
        assert_eq!(outcome.exit_code(), 3);
        assert!(outcome.line().contains(why), "{outcome:?}");
        assert_eq!(w.calls, [""; 0]);
    }
}

#[test]
fn a_good_run_leaves_the_18_files_and_drops_the_branch() {
    let mut w = made("good");
    fs::write(w.out.join("build.log"), "kept").unwrap();
    let outcome = w.run(Purpose::Cut);
    assert_eq!(outcome.exit_code(), 0, "{outcome:?}");
    assert_eq!(
        w.calls,
        [
            "push a1b2c3d4e5f6a7b8 release-build/cut",
            r#"dispatch release-build/cut {"version":"v1.2.3"}"#,
            "fetch 901 release-files",
            "fetch 901 app-symbols",
            "drop release-build/cut",
        ]
    );
    let mut want: Vec<String> = w.files.iter().map(|(name, _)| name.clone()).collect();
    assert_eq!(want.len(), 18);
    want.push("build.log".to_string());
    want.sort();
    assert_eq!(names_in(&w.out), want);
    assert_eq!(w.said.len(), 2, "{:?}", w.said);
    assert!(w.said[0].contains(RUN), "{:?}", w.said);
    assert!(w.said[1].contains("1 min"), "{:?}", w.said);
}

#[test]
fn a_trial_needs_no_switch_and_has_its_own_branch() {
    let mut w = made("trial");
    w.switch = Ok(None);
    assert_eq!(w.run(Purpose::Trial).exit_code(), 0);
    assert!(w.calls[0].ends_with(" release-build/trial"));
    assert_eq!(w.calls.last().unwrap(), "drop release-build/trial");
}

#[test]
fn an_older_run_and_a_run_of_another_commit_are_not_taken() {
    let mut w = made("other-run");
    w.new_runs = vec![("902", "ffff"), ("901", SHA)];
    assert_eq!(w.run(Purpose::Cut).exit_code(), 0);
    assert!(
        w.calls.contains(&"fetch 901 release-files".to_string()),
        "{:?}",
        w.calls
    );

    let mut w = made("no-run");
    w.new_runs = vec![("902", "ffff")];
    let began = w.clock;
    assert_eq!(w.fails(), "the run did not start");
    assert!((120..=130).contains(&(w.clock - began)), "{}", w.clock);
}

#[test]
fn a_refused_push_or_dispatch_fails_with_its_reason() {
    let mut w = made("push");
    w.push_error = Some("Push refused: commit abc rejected");
    assert_eq!(w.fails(), "Push refused: commit abc rejected");
    assert_eq!(w.calls.len(), 2, "{:?}", w.calls);

    let mut w = made("dispatch");
    w.dispatch_error = Some("HTTP 422");
    assert_eq!(w.fails(), "HTTP 422");
}

#[test]
fn a_branch_that_cannot_be_removed_is_said_and_the_files_count() {
    let mut w = made("left");
    w.drop_error = Some("HTTP 403");
    assert_eq!(w.run(Purpose::Cut).exit_code(), 0);
    assert_eq!(
        w.said.last().unwrap(),
        "branch release-build/cut is still on GitHub: HTTP 403"
    );
}

#[test]
fn a_red_run_names_its_red_jobs_and_its_address() {
    let mut w = made("red");
    w.conclusion = Some("failure");
    let line = w.fails();
    assert!(line.contains("red jobs: mac-plus, mac-dev"), "{line}");
    assert!(!line.contains("windows") && line.contains(RUN), "{line}");
    assert!(!w.calls.iter().any(|call| call.starts_with("fetch")));
}

#[test]
fn the_limit_of_90_minutes_cancels_the_run() {
    let mut w = made("limit");
    w.conclusion = None;
    let began = w.clock;
    let line = w.fails();
    assert!(line.contains("90 minutes") && line.contains(RUN), "{line}");
    assert!(w.calls.contains(&"cancel 901".to_string()));
    let waited = w.clock - began;
    assert!((5_300..=5_400).contains(&waited), "{waited}");
}

#[test]
fn a_stop_cancels_the_run() {
    let mut w = made("stop");
    w.stop_after = Some(2);
    let line = w.fails();
    assert!(line.contains("stopped") && line.contains(RUN), "{line}");
    assert!(w.calls.contains(&"cancel 901".to_string()));
}

#[test]
fn a_look_that_fails_is_said_once_and_the_wait_goes_on() {
    let mut w = made("unread");
    w.unread_looks = 2;
    assert_eq!(w.run(Purpose::Cut).exit_code(), 0);
    let told = w.said.iter().filter(|line| line.contains("HTTP 502"));
    assert_eq!(told.count(), 1, "{:?}", w.said);
}

#[test]
fn a_missing_file_an_empty_one_and_a_wrong_hash_leave_no_file() {
    for (name, text, why) in [
        ("PR-Watch-Plus-v1.2.3.zip", None, "is missing"),
        ("ticket-workflow-v1.2.3.sha256", None, "is missing"),
        ("PR-Watch-Dev-v1.2.3.dmg", Some(""), "is empty"),
        ("pr-watch-v1.2.3", Some("another build"), "has not the hash"),
    ] {
        let mut w = made("bad-file");
        w.change(name, text);
        let line = w.fails();
        assert!(line.contains(&format!("{name} {why}")), "{line}");
        assert!(line.contains(RUN), "{line}");
    }
}

#[test]
fn the_symbol_table_of_the_build_takes_the_place_of_the_older_one() {
    let mut w = made("table");
    older_table(&w.checkout);
    for build in ["first", "second"] {
        w.calls.clear();
        assert_eq!(w.run(Purpose::Cut).exit_code(), 0, "{build}");
        let names = w.table().join("Contents/Resources/DWARF/pr-watch-app");
        assert_eq!(fs::read_to_string(names).unwrap(), NAMES, "{build}");
    }
    let place = fs::symlink_metadata(w.table()).unwrap();
    assert!(place.is_symlink(), "cargo cannot replace a folder there");
    assert_eq!(
        names_in(w.table().parent().unwrap()),
        ["app-symbols", "deps", "pr-watch-app.dSYM"]
    );
    assert_eq!(
        names_in(&w.table().with_file_name("app-symbols")),
        ["pr-watch-app.dSYM"]
    );
}

#[test]
fn without_a_symbol_table_the_files_count_and_the_older_table_is_gone() {
    for symbols in [Table::NoArtifact, Table::BrokenTar, Table::OtherTar] {
        let mut w = made("no-table");
        w.symbols = symbols;
        older_table(&w.checkout);
        let outcome = w.run(Purpose::Cut);
        assert_eq!(outcome.exit_code(), 0, "{outcome:?}");
        assert_eq!(names_in(&w.out).len(), 18);
        assert!(fs::symlink_metadata(w.table()).is_err());
        assert_eq!(names_in(w.table().parent().unwrap()), ["deps"]);
        let told = w.said.last().unwrap();
        assert!(told.contains("symbol table is not here"), "{told}");
    }
}

#[test]
fn files_github_did_not_build_leave_the_symbol_table_alone() {
    let mut w = made("table-red");
    w.conclusion = Some("failure");
    older_table(&w.checkout);
    w.fails();
    assert!(w.table().exists());
}

#[test]
fn a_push_of_its_branches_starts_no_workflow() {
    for purpose in [Purpose::Cut, Purpose::Trial] {
        let branch = purpose.branch();
        assert!(branch.starts_with(BRANCH_PREFIX), "{branch}");
        no_push_trigger_hits(&branch);
    }
}

fn git(folder: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn zipped(files: &[(String, String)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(text.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

struct Asked {
    line: String,
    body: String,
}

fn asked(stream: &mut impl Read) -> Asked {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let text = String::from_utf8_lossy(&raw).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .map_or(0, |(_, length)| length.trim().parse().unwrap());
            if body.len() >= length {
                return Asked {
                    line: head.lines().next().unwrap().replace(" HTTP/1.1", ""),
                    body: body.to_string(),
                };
            }
        }
        let read = stream.read(&mut chunk).unwrap();
        assert!(read > 0, "the request ended early: {text}");
        raw.extend_from_slice(&chunk[..read]);
    }
}

fn github(replies: impl FnOnce(&str) -> Vec<Vec<u8>>) -> (String, thread::JoinHandle<Vec<Asked>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let replies = replies(&base);
    let served = thread::spawn(move || {
        replies
            .into_iter()
            .map(|body| {
                let (mut stream, _) = listener.accept().unwrap();
                let asked = asked(&mut stream);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                stream.write_all(head.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
                asked
            })
            .collect()
    });
    (base, served)
}

fn checkout(name: &str) -> PathBuf {
    let dir = temp_dir(name);
    git(&dir, &["init", "-q", "--bare", "remote.git"]);
    git(&dir, &["init", "-q", "work"]);
    let work = dir.join("work");
    git(&work, &["commit", "-q", "--allow-empty", "-m", "Release"]);
    let security = dir.join("security");
    fs::write(&security, "#!/bin/sh\necho tok\n").unwrap();
    fs::set_permissions(&security, fs::Permissions::from_mode(0o755)).unwrap();
    dir
}

fn command(dir: &Path, base: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "release-build", VERSION, "--out"])
        .arg(dir.join("out"))
        .current_dir(dir.join("work"))
        .env("PR_WATCH_TOOLS", dir.join("tools"))
        .env("PRW_GITHUB_API", base)
        .env("PRW_SECURITY_COMMAND", dir.join("security"))
        .output()
        .unwrap()
}

#[test]
fn the_command_asks_github_for_the_workflow_and_unpacks_its_artifact() {
    let dir = checkout("command");
    let work = dir.join("work");
    let remote = dir.join("remote.git");
    git(
        &work,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    let head = git(&work, &["rev-parse", "HEAD"]);
    let files = release_files();
    let (base, served) = github(|base| {
        let run = json!({"id": 901, "head_sha": head});
        [
            json!({"name": "RELEASE_BUILDS", "value": "on"}),
            json!({"workflow_runs": []}),
            json!({}),
            json!({"workflow_runs": [run]}),
            json!({"status": "completed", "conclusion": "success"}),
            json!({"jobs": []}),
            json!({"artifacts": [{
                "name": "release-files",
                "expired": false,
                "archive_download_url": format!("{base}/zip"),
            }]}),
        ]
        .iter()
        .map(|reply| reply.to_string().into_bytes())
        .chain([zipped(&files), br#"{"artifacts": []}"#.to_vec()])
        .collect()
    });
    let out = command(&dir, &base);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(names_in(&dir.join("out")).len(), 18);
    assert_eq!(git(&remote, &["branch", "--list"]), "");
    let asked = served.join().unwrap();
    let lines: Vec<&str> = asked.iter().map(|ask| ask.line.as_str()).collect();
    let runs = format!("GET /repos/st4s1k/pr-watch/actions/workflows/release-build.yml/runs?head_sha={head}&branch=release-build/cut&per_page=20");
    let runs = runs.as_str();
    assert_eq!(
        lines,
        [
            "GET /repos/st4s1k/pr-watch/actions/variables/RELEASE_BUILDS",
            runs,
            "POST /repos/st4s1k/pr-watch/actions/workflows/release-build.yml/dispatches",
            runs,
            "GET /repos/st4s1k/pr-watch/actions/runs/901",
            "GET /repos/st4s1k/pr-watch/actions/runs/901/jobs?per_page=100",
            "GET /repos/st4s1k/pr-watch/actions/runs/901/artifacts?per_page=100",
            "GET /zip",
            "GET /repos/st4s1k/pr-watch/actions/runs/901/artifacts?per_page=100",
        ]
    );
    let sent: Value = serde_json::from_str(&asked[2].body).unwrap();
    assert_eq!(
        sent,
        json!({"ref": "release-build/cut", "inputs": {"version": VERSION}})
    );
}

#[test]
fn cloud_release_cut_holds_and_drops_marker_while_trial_and_switched_off_skip_it() {
    let mut w = made("cloud-mark-ok");
    let state = temp_dir("cloud-mark-ok-state");
    w.state = Some(state.clone());
    assert_eq!(w.run(Purpose::Cut).exit_code(), 0);
    assert!(w.marker_active_during_wait);
    assert!(!state.join(CLOUD_MARKER).exists());

    let mut w = made("cloud-mark-fail");
    let state = temp_dir("cloud-mark-fail-state");
    w.state = Some(state.clone());
    w.conclusion = Some("failure");
    w.fails();
    assert!(w.marker_active_during_wait);
    assert!(!state.join(CLOUD_MARKER).exists());

    let mut w = made("cloud-mark-off");
    let state = temp_dir("cloud-mark-off-state");
    w.state = Some(state.clone());
    w.switch = Ok(Some("off"));
    assert_eq!(w.run(Purpose::Cut).exit_code(), 3);
    assert!(!w.marker_active_during_wait);
    assert!(!state.join(CLOUD_MARKER).exists());

    let mut w = made("cloud-mark-trial");
    let state = temp_dir("cloud-mark-trial-state");
    w.state = Some(state.clone());
    assert_eq!(w.run(Purpose::Trial).exit_code(), 0);
    assert!(!w.marker_active_during_wait);
    assert!(!state.join(CLOUD_MARKER).exists());
}
