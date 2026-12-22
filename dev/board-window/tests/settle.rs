use prw_dev::settle::{handover, refusals, Fix, Lesson, Settle};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

struct Repo(PathBuf);

impl Repo {
    fn new(name: &str) -> Repo {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("settle-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("dev/state")).unwrap();
        fs::write(
            dir.join("DECISIONS.md"),
            "- **Chats settle by topic, not by size.** ...\n",
        )
        .unwrap();
        Repo(dir)
    }

    fn tools(&self) -> PathBuf {
        self.0.join("dev")
    }

    fn flag(&self) -> PathBuf {
        self.tools().join("state/.settle-clear")
    }

    fn run(&self, cmd: &str, input: &str) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .args(["settle", cmd])
            .env("PR_WATCH_TOOLS", self.tools())
            .arg(self.tools())
            .env("HOME", self.0.join("home"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        child.wait_with_output().unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn settle(points: &[&str], carried: &str, lessons: Vec<Lesson>) -> Settle {
    Settle {
        topic: "build-rows".into(),
        done: false,
        points: points
            .iter()
            .map(std::string::ToString::to_string)
            .collect(),
        carried: carried.into(),
        from: String::new(),
        lessons,
    }
}

fn lesson(seen: u32, fix: Fix, by: &str) -> Lesson {
    Lesson {
        rule: "Rows by number".into(),
        seen,
        fix,
        by: by.into(),
        mistake: "the build row lost its number".into(),
    }
}

const TABLE: &str = "| Rule | Enforced by | The past mistake |\n|---|---|---|\n";

fn real(fix: Fix, by: &str, rule: &str, mistake: &str) -> Lesson {
    Lesson {
        rule: rule.into(),
        seen: 1,
        fix,
        by: by.into(),
        mistake: mistake.into(),
    }
}

fn checks_file(repo: &Repo) -> PathBuf {
    repo.tools().join("memory/checks.md")
}

fn save_lessons(repo: &Repo, lessons: Vec<Lesson>) -> Output {
    let s = settle(&["DECISIONS.md:1"], "", lessons);
    repo.run("save", &serde_json::to_string(&s).unwrap())
}

fn preset_checks(repo: &Repo, text: &str) {
    fs::create_dir_all(repo.tools().join("memory")).unwrap();
    fs::write(checks_file(repo), text).unwrap();
}

fn tooltip() -> Lesson {
    real(
        Fix::Decision,
        "decisions/the-window-and-the-devboard-share-one-egui-toolkit.md",
        "A tooltip never takes the click",
        "a tooltip over a button ate the click",
    )
}

#[test]
fn a_decision_lesson_adds_no_row() {
    let repo = Repo::new("row-decision");
    fs::create_dir_all(repo.0.join("decisions")).unwrap();
    fs::write(
        repo.0
            .join("decisions/the-window-and-the-devboard-share-one-egui-toolkit.md"),
        "x\n",
    )
    .unwrap();
    let before = format!("{TABLE}| a | b | c |\n");
    preset_checks(&repo, &before);
    let out = save_lessons(&repo, vec![tooltip()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(fs::read_to_string(checks_file(&repo)).unwrap(), before);
}

#[test]
fn a_memory_lesson_held_by_another_note_adds_no_row() {
    let repo = Repo::new("row-memory-note");
    fs::create_dir_all(repo.tools().join("memory")).unwrap();
    fs::write(repo.tools().join("memory/source-order.md"), "x\n").unwrap();
    let before = format!("{TABLE}| a | b | c |\n");
    preset_checks(&repo, &before);
    let lesson = real(
        Fix::Memory,
        "dev/memory/source-order.md",
        "Sources card lists are the maintainer's",
        "the list was reordered",
    );
    let out = save_lessons(&repo, vec![lesson]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(fs::read_to_string(checks_file(&repo)).unwrap(), before);
}

#[test]
fn a_check_lesson_by_a_queued_item_adds_one_row() {
    let repo = Repo::new("row-check");
    fs::create_dir_all(repo.0.join("home/.pr-watch-dev/queue/tools")).unwrap();
    fs::write(
        repo.0.join("home/.pr-watch-dev/queue/tools/some-item.json"),
        "{}",
    )
    .unwrap();
    let before = format!("{TABLE}| a | b | c |\n");
    preset_checks(&repo, &before);
    let lesson = real(
        Fix::Check,
        "~/.pr-watch-dev/queue/tools/some-item.json",
        "A rule",
        "a mistake",
    );
    let out = save_lessons(&repo, vec![lesson]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let after = fs::read_to_string(checks_file(&repo)).unwrap();
    assert_eq!(
        after,
        format!("{before}| A rule | ~/.pr-watch-dev/queue/tools/some-item.json | a mistake |\n")
    );
}

#[test]
fn a_memory_lesson_by_checks_or_no_file_adds_a_row() {
    let repo = Repo::new("row-memory-own");
    let lessons = vec![
        real(
            Fix::Memory,
            "dev/memory/checks.md",
            "Rule one",
            "mistake one",
        ),
        real(Fix::Memory, "", "Rule two", "mistake two"),
    ];
    let out = save_lessons(&repo, lessons);
    assert_eq!(out.status.code(), Some(0));
    let after = fs::read_to_string(checks_file(&repo)).unwrap();
    assert_eq!(
        after.lines().filter(|l| l.starts_with("| Rule ")).count(),
        3
    );
    assert!(after.contains("| Rule one |") && after.contains("| Rule two |"));
}

#[test]
fn a_row_after_a_file_with_no_last_newline_starts_its_own_line() {
    let repo = Repo::new("row-no-newline");
    let old = "| queuedir picture-yes | DECISIONS.md | a past mistake |";
    preset_checks(&repo, &format!("{TABLE}{old}"));
    let out = save_lessons(
        &repo,
        vec![real(
            Fix::Check,
            "DECISIONS.md",
            "A new rule",
            "a new mistake",
        )],
    );
    assert_eq!(out.status.code(), Some(0));
    let after = fs::read_to_string(checks_file(&repo)).unwrap();
    assert_eq!(
        after,
        format!("{TABLE}{old}\n| A new rule | DECISIONS.md | a new mistake |\n")
    );
    assert!(!after.contains("\n\n|"));
}

#[test]
fn a_save_adding_no_row_leaves_checks_byte_for_byte() {
    let repo = Repo::new("row-none");
    fs::create_dir_all(repo.0.join("decisions")).unwrap();
    fs::write(
        repo.0
            .join("decisions/the-window-and-the-devboard-share-one-egui-toolkit.md"),
        "x\n",
    )
    .unwrap();
    let before = format!("{TABLE}| a | b | c |");
    preset_checks(&repo, &before);
    let out = save_lessons(&repo, vec![tooltip()]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(fs::read_to_string(checks_file(&repo)).unwrap(), before);
}

fn sized_checks(repo: &Repo, total: usize) {
    let head = format!("{TABLE}| ");
    let tail = " |\n";
    let filler = "x".repeat(total - head.len() - tail.len());
    preset_checks(repo, &format!("{head}{filler}{tail}"));
}

#[test]
fn a_save_over_the_checks_limit_writes_nothing() {
    let repo = Repo::new("limit-over");
    sized_checks(&repo, 46_000);
    let before = fs::read(checks_file(&repo)).unwrap();
    let mistake = "m".repeat(200);
    let out = save_lessons(
        &repo,
        vec![real(Fix::Check, "DECISIONS.md", "A rule", &mistake)],
    );
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(
        said.contains("46080") && said.contains("over the limit"),
        "{said}"
    );
    assert_eq!(fs::read(checks_file(&repo)).unwrap(), before);
    assert!(!repo.tools().join("state/settle-handover.md").exists());
    assert!(!repo.flag().exists());
}

#[test]
fn a_save_ending_at_the_limit_appends() {
    let repo = Repo::new("limit-at");
    let row = "| A rule | DECISIONS.md | a mistake |\n";
    sized_checks(&repo, 46_080 - row.len());
    let out = save_lessons(
        &repo,
        vec![real(Fix::Check, "DECISIONS.md", "A rule", "a mistake")],
    );
    assert_eq!(out.status.code(), Some(0));
    let after = fs::read_to_string(checks_file(&repo)).unwrap();
    assert_eq!(after.len(), 46_080);
    assert!(after.ends_with(row));
}

#[test]
fn a_save_with_no_row_is_not_measured() {
    let repo = Repo::new("limit-none");
    sized_checks(&repo, 47_000);
    let before = fs::read(checks_file(&repo)).unwrap();
    let out = save_lessons(&repo, vec![]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(fs::read(checks_file(&repo)).unwrap(), before);
}

#[test]
fn flag_set_prints_clear_once_and_clears_flag() {
    let repo = Repo::new("flag");
    fs::write(repo.flag(), "").unwrap();
    let out = repo.run("stop", "");
    assert_eq!(
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).as_ref()
        ),
        (Some(0), "clear\n")
    );
    assert!(!repo.flag().exists());
    let again = repo.run("stop", "");
    assert_eq!(
        (again.status.code(), again.stdout.as_slice()),
        (Some(0), &b""[..])
    );
}

#[test]
fn no_flag_types_nothing() {
    let repo = Repo::new("noflag");
    let out = repo.run("stop", "");
    assert_eq!(
        (out.status.code(), out.stdout.as_slice()),
        (Some(0), &b""[..])
    );
}

#[test]
fn carried_message_in_handover() {
    let repo = Repo::new("carried");
    let json = serde_json::to_string(&settle(
        &["DECISIONS.md:1"],
        "what about the build row numbers?",
        vec![],
    ))
    .unwrap();
    let out = repo.run("save", &json);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let hand = fs::read_to_string(repo.tools().join("state/settle-handover.md")).unwrap();
    assert!(hand.contains("what about the build row numbers?"), "{hand}");
    assert!(repo.flag().exists());
}

#[test]
fn lesson_seen_twice_as_memory_refused() {
    let repo = Repo::new("twice");
    let s = settle(
        &["DECISIONS.md:1"],
        "",
        vec![lesson(2, Fix::Memory, "memory/queuing.md")],
    );
    let said = refusals(&s, &repo.0);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("Rows by number") && said[0].contains("needs a check"),
        "{said:?}"
    );
    let out = repo.run("save", &serde_json::to_string(&s).unwrap());
    assert_eq!(out.status.code(), Some(1));
    assert!(!repo.flag().exists());
    assert!(!repo.tools().join("state/settle-handover.md").exists());
    assert!(!repo.tools().join("memory/checks.md").exists());
}

#[test]
fn check_lesson_kept_in_the_table() {
    let repo = Repo::new("check");
    let named_nothing = settle(
        &["DECISIONS.md:1"],
        "",
        vec![lesson(2, Fix::Check, "a test somewhere")],
    );
    assert_eq!(refusals(&named_nothing, &repo.0).len(), 1);
    let s = settle(
        &["DECISIONS.md:1"],
        "",
        vec![lesson(2, Fix::Check, "DECISIONS.md")],
    );
    assert_eq!(refusals(&s, &repo.0), Vec::<String>::new());
    assert_eq!(
        repo.run("save", &serde_json::to_string(&s).unwrap())
            .status
            .code(),
        Some(0)
    );
    let table = fs::read_to_string(repo.tools().join("memory/checks.md")).unwrap();
    assert!(
        table.starts_with("| Rule | Enforced by | The past mistake |"),
        "{table}"
    );
    assert!(
        table.contains("| Rows by number | DECISIONS.md | the build row lost its number |"),
        "{table}"
    );
}

#[test]
fn handover_holds_paths_only() {
    let repo = Repo::new("paths");
    fs::write(repo.0.join("DECISIONS.md"), "x\n".repeat(7000)).unwrap();
    let good = settle(&["DECISIONS.md:6160", "DECISIONS.md#chats"], "", vec![]);
    assert_eq!(refusals(&good, &repo.0), Vec::<String>::new());
    let copied = settle(&["Chats settle by topic, not by size"], "", vec![]);
    let said = refusals(&copied, &repo.0);
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("not a path"), "{said:?}");
    assert_eq!(
        refusals(&settle(&["dev/topics/none.md"], "", vec![]), &repo.0).len(),
        1
    );
    let mut done = settle(&["DECISIONS.md:6160"], "and the rows?", vec![]);
    done.done = true;
    let text = handover(&done);
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(
        lines,
        [
            "# Closed: build-rows",
            "Read when needed:",
            "- DECISIONS.md:6160",
            "The maintainer's message, answer it first:",
            "and the rows?"
        ]
    );
}

#[test]
fn handover_of_an_open_topic_says_still_open() {
    let text = handover(&settle(
        &["~/.pr-watch-dev/topics/build-rows.md"],
        "",
        vec![],
    ));
    let lines: Vec<&str> = text.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines[0], "# Handed over: build-rows (still open)");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("~/.pr-watch-dev/topics/build-rows.md") && l.contains("first")),
        "{lines:?}"
    );
    assert!(!text.contains("Closed"));
}

#[test]
fn done_topic_is_deleted_without_archiving() {
    let repo = Repo::new("done");
    fs::create_dir_all(repo.tools().join("topics")).unwrap();
    fs::write(repo.tools().join("topics/build-rows.md"), "# build-rows\n").unwrap();
    let mut s = settle(&["DECISIONS.md:1"], "", vec![]);
    s.done = true;
    assert_eq!(
        repo.run("save", &serde_json::to_string(&s).unwrap())
            .status
            .code(),
        Some(0)
    );
    assert!(!repo.tools().join("topics/build-rows.md").exists());
    assert!(!repo.tools().join("topics/done").exists());
}

#[test]
fn stale_flag_prints_nothing() {
    let repo = Repo::new("stale");
    let flag = fs::File::create(repo.flag()).unwrap();
    flag.set_modified(std::time::SystemTime::now() - Duration::from_secs(600))
        .unwrap();
    let out = repo.run("stop", "");
    assert_eq!(
        (out.status.code(), out.stdout.as_slice()),
        (Some(0), &b""[..])
    );
    assert!(!repo.flag().exists());
}

#[test]
fn bad_topic_names_and_a_done_topics_own_file_refused() {
    let repo = Repo::new("names");
    fs::create_dir_all(repo.tools().join("topics")).unwrap();
    fs::write(repo.tools().join("topics/build-rows.md"), "# build-rows\n").unwrap();
    for name in ["", "a/b", "../x"] {
        let mut s = settle(&["DECISIONS.md:1"], "", vec![]);
        s.topic = name.into();
        let said = refusals(&s, &repo.0);
        assert_eq!(said.len(), 1, "{name:?}");
        assert!(
            said[0].contains("~/.pr-watch-dev/topics/<name>.md"),
            "{said:?}"
        );
    }
    assert_eq!(refusals(&settle(&[], "", vec![]), &repo.0).len(), 1);
    let mut s = settle(&["dev/topics/build-rows.md"], "", vec![]);
    assert_eq!(refusals(&s, &repo.0), Vec::<String>::new());
    s.done = true;
    assert_eq!(refusals(&s, &repo.0).len(), 1);
}

#[test]
fn a_pipe_or_line_break_keeps_its_table_row() {
    let repo = Repo::new("pipes");
    let mut l = lesson(1, Fix::Check, "DECISIONS.md");
    l.mistake = "a | b\nc".into();
    let s = settle(&["DECISIONS.md:1"], "", vec![l]);
    assert_eq!(
        repo.run("save", &serde_json::to_string(&s).unwrap())
            .status
            .code(),
        Some(0)
    );
    let table = fs::read_to_string(repo.tools().join("memory/checks.md")).unwrap();
    assert!(
        table.contains("| Rows by number | DECISIONS.md | a \\| b c |\n"),
        "{table}"
    );
    assert!(!table.contains("\n\n|"), "{table}");
}

#[test]
fn a_mistyped_field_is_refused() {
    let repo = Repo::new("typo");
    let out = repo.run("save", r#"{"topic": "x", "point": ["DECISIONS.md:1"]}"#);
    assert_eq!(out.status.code(), Some(1));
    assert!(!repo.flag().exists());
}

#[test]
fn a_carried_picture_needs_its_saved_copy() {
    let repo = Repo::new("picture");
    let carried = "look at [Image #7] please";
    let json = serde_json::to_string(&settle(&["DECISIONS.md:1"], carried, vec![])).unwrap();
    let out = repo.run("save", &json);
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("#7") && said.contains("~/.pr-watch-dev/topics/images/build-rows-7.png"),
        "{said}"
    );
    fs::create_dir_all(repo.tools().join("topics/images")).unwrap();
    fs::write(repo.tools().join("topics/images/build-rows-7.png"), "x").unwrap();
    let json = serde_json::to_string(&settle(&["DECISIONS.md:1"], carried, vec![])).unwrap();
    assert_eq!(repo.run("save", &json).status.code(), Some(1));
    fs::write(repo.tools().join("topics/images/7.png"), "x").unwrap();
    let bare = serde_json::to_string(&settle(
        &["DECISIONS.md:1", "dev/topics/images/7.png"],
        carried,
        vec![],
    ))
    .unwrap();
    assert_eq!(repo.run("save", &bare).status.code(), Some(1));
    let json = serde_json::to_string(&settle(
        &["DECISIONS.md:1", "dev/topics/images/build-rows-7.png"],
        carried,
        vec![],
    ))
    .unwrap();
    let out = repo.run("save", &json);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

fn carried_from(from: &str, carried: &str) -> Settle {
    Settle {
        topic: "review-now-empty".into(),
        from: from.into(),
        ..settle(&["DECISIONS.md:1"], carried, vec![])
    }
}

fn waiting(repo: &Repo, name: &str, state: &str) {
    fs::create_dir_all(repo.tools().join("topics")).unwrap();
    fs::write(
        repo.tools().join(format!("topics/{name}.md")),
        format!("# {name}\nState: {state}\n"),
    )
    .unwrap();
}

#[test]
fn a_carried_picture_of_a_waiting_topic_is_checked_under_its_name() {
    let repo = Repo::new("from");
    waiting(&repo, "sessions-plan-row", "open");
    fs::create_dir_all(repo.tools().join("topics/images")).unwrap();
    fs::write(
        repo.tools().join("topics/images/review-now-empty-5.png"),
        "x",
    )
    .unwrap();
    fs::write(
        repo.tools().join("topics/images/sessions-plan-row-5.png"),
        "x",
    )
    .unwrap();
    let mut s = carried_from("sessions-plan-row", "[Image #5]");
    s.points
        .push("dev/topics/images/review-now-empty-5.png".into());
    let said = refusals(&s, &repo.0);
    assert!(
        said.iter().any(|l| l.contains("sessions-plan-row-5.png")),
        "{said:?}"
    );
    s.points
        .push("dev/topics/images/sessions-plan-row-5.png".into());
    assert_eq!(refusals(&s, &repo.0), Vec::<String>::new());
}

#[test]
fn from_needs_a_waiting_topic_and_its_message() {
    let repo = Repo::new("fromwait");
    let s = carried_from("sessions-plan-row", "[Image #5]");
    let said = refusals(&s, &repo.0);
    assert!(
        said.iter()
            .any(|l| l.contains("~/.pr-watch-dev/topics/sessions-plan-row.md")),
        "{said:?}"
    );
    waiting(&repo, "sessions-plan-row", "closed");
    assert!(
        refusals(&s, &repo.0)
            .iter()
            .any(|l| l.contains("State: open")),
        "not open or asking"
    );
    waiting(&repo, "sessions-plan-row", "open");
    let empty = carried_from("sessions-plan-row", " ");
    assert!(
        refusals(&empty, &repo.0)
            .iter()
            .any(|l| l.contains("carried")),
        "nothing carried"
    );
}

#[test]
fn the_handover_names_the_waiting_topic_it_opens() {
    let s = carried_from("sessions-plan-row", "[Image #5]");
    let hand = handover(&s);
    assert!(hand.contains("No new message. The waiting topic sessions-plan-row opens now (~/.pr-watch-dev/topics/sessions-plan-row.md). Its message, answer it first:\n[Image #5]"), "{hand}");
    assert!(!hand.contains("The maintainer's message"), "{hand}");
    let new = handover(&settle(&["DECISIONS.md:1"], "hello", vec![]));
    assert!(
        new.contains("The maintainer's message, answer it first:\nhello")
            && !new.contains("No new message"),
        "{new}"
    );
}

fn cleared(repo: &Repo, sid: &str, name: Option<&str>) {
    let mut hook = serde_json::json!({ "source": "clear", "session_id": sid });
    if let Some(name) = name {
        hook["session_title"] = name.into();
    }
    started(repo, &hook);
}

fn started(repo: &Repo, hook: &serde_json::Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["topics", "start"])
        .env("PR_WATCH_TOOLS", repo.tools())
        .arg(repo.tools())
        .env("HOME", &repo.0)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(hook.to_string().as_bytes())
        .unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

fn resume_with(tools: &Path, sid: &str, more: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["settle", "resume"])
        .env("PR_WATCH_TOOLS", tools)
        .arg(tools)
        .arg(sid)
        .args(more)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn resume(tools: &Path, sid: &str) -> String {
    resume_with(tools, sid, &[])
}

#[test]
fn the_dev_chats_clear_gets_resume_once() {
    let repo = Repo::new("resume");
    cleared(&repo, "s1", Some("pr-watch-dev"));
    assert_eq!(resume(&repo.tools(), "s1"), "resume\n");
    assert_eq!(resume(&repo.tools(), "s1"), "");
    cleared(&repo, "s2", Some("pr-watch-dev"));
    assert_eq!(
        resume_with(&repo.tools(), "s2", &["a word of the old mod"]),
        "resume\n"
    );
    let log = fs::read_to_string(repo.tools().join("state/settle-resume.log")).unwrap();
    let said: Vec<&str> = log
        .lines()
        .map(|l| l.splitn(3, ' ').nth(2).unwrap())
        .collect();
    assert_eq!(
        said,
        [
            "s1 grant left by the start hook",
            "s1 asked: resume",
            "s1 asked: no resume, no grant waiting",
            "s2 grant left by the start hook",
            "s2 asked: resume",
        ]
    );
}

#[test]
fn a_clear_in_a_session_of_another_name_or_none_gets_no_resume() {
    let repo = Repo::new("resume-worker");
    cleared(&repo, "s1", Some("temp-worker-1"));
    cleared(&repo, "s2", None);
    let tools = repo.tools();
    let asks: [(&str, &[&str]); 3] = [("s1", &["pr-watch-dev"]), ("s2", &[]), ("s3", &[])];
    let answers: Vec<String> = asks
        .into_iter()
        .map(|(sid, more)| {
            let tools = tools.clone();
            std::thread::spawn(move || resume_with(&tools, sid, more))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| t.join().unwrap())
        .collect();
    assert_eq!(answers, ["", "", ""]);
}

#[test]
fn an_ask_waits_for_a_grant_the_hook_leaves_a_moment_later() {
    let repo = Repo::new("resume-late");
    let tools = repo.tools();
    let ask = std::thread::spawn(move || resume(&tools, "s1"));
    std::thread::sleep(Duration::from_millis(400));
    cleared(&repo, "s1", Some("pr-watch-dev"));
    assert_eq!(ask.join().unwrap(), "resume\n");
}

#[test]
fn handlers_asking_at_the_same_moment_get_one_resume() {
    let repo = Repo::new("resume-race");
    cleared(&repo, "same", Some("pr-watch-dev"));
    let tools = repo.tools();
    let answers: Vec<String> = (0..8)
        .map(|_| {
            let tools = tools.clone();
            std::thread::spawn(move || resume(&tools, "same"))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| t.join().unwrap())
        .collect();
    assert_eq!(
        answers.iter().filter(|a| a.as_str() == "resume\n").count(),
        1,
        "{answers:?}"
    );
}

fn topic_file(repo: &Repo, name: &str, state: &str) {
    fs::create_dir_all(repo.tools().join("topics")).unwrap();
    fs::write(
        repo.tools().join(format!("topics/{name}.md")),
        format!("# {name}\n\nA topic.\nState: {state}\n"),
    )
    .unwrap();
}

fn saving(topic: &str) -> Settle {
    Settle {
        topic: topic.into(),
        ..settle(&["DECISIONS.md:1"], "", vec![])
    }
}

#[test]
fn save_allows_another_topic_with_state_open() {
    let repo = Repo::new("openother");
    topic_file(&repo, "a", "open. Opened: 2026-11-06 10:14.");
    topic_file(&repo, "b", "open. Opened: 2026-11-06 10:14.");
    let s = saving("a");
    assert!(
        refusals(&s, &repo.0).is_empty(),
        "{:?}",
        refusals(&s, &repo.0)
    );
    let out = repo.run("save", &serde_json::to_string(&s).unwrap());
    assert_eq!(out.status.code(), Some(0));
    assert!(repo.flag().exists());
}

#[test]
fn save_passes_when_a_topic_has_state_asking() {
    let repo = Repo::new("askingother");
    topic_file(&repo, "a", "open. Opened: 2026-11-06 10:14.");
    topic_file(
        &repo,
        "b",
        "asking (needs a yes). Opened: 2026-11-06 10:14.",
    );
    let s = saving("a");
    assert!(
        refusals(&s, &repo.0).is_empty(),
        "{:?}",
        refusals(&s, &repo.0)
    );
    assert_eq!(
        repo.run("save", &serde_json::to_string(&s).unwrap())
            .status
            .code(),
        Some(0)
    );
}

#[test]
fn save_passes_when_the_other_topic_waits_and_mode_notes_are_no_topics() {
    let repo = Repo::new("waitother");
    topic_file(&repo, "a", "open. Opened: 2026-11-06 10:14.");
    topic_file(&repo, "b", "waiting (after a). Opened: 2026-11-06 10:14.");
    topic_file(&repo, "away", "open. Opened: 2026-11-05 03:45.");
    let s = saving("a");
    assert!(
        refusals(&s, &repo.0).is_empty(),
        "{:?}",
        refusals(&s, &repo.0)
    );
    assert_eq!(
        repo.run("save", &serde_json::to_string(&s).unwrap())
            .status
            .code(),
        Some(0)
    );
}

fn stop_in(repo: &Repo, title: Option<&str>) -> String {
    let hook = title.map_or(String::new(), |t| {
        serde_json::json!({ "session_title": t }).to_string()
    });
    String::from_utf8_lossy(&repo.run("stop", &hook).stdout).into_owned()
}

const CHAT: Option<&str> = Some("pr-watch-dev");

#[test]
fn a_settled_topic_is_asked_at_each_stop() {
    let repo = Repo::new("ask-each");
    topic_file(&repo, "a", "settled");
    for _ in 0..3 {
        assert_eq!(stop_in(&repo, CHAT), "settle\n");
    }
}

#[test]
fn other_states_ask_nothing() {
    let repo = Repo::new("ask-states");
    for state in ["asking", "waiting", "open", "digging", "closed"] {
        topic_file(&repo, state, state);
    }
    assert_eq!(stop_in(&repo, CHAT), "");
}

#[test]
fn the_flag_wins_and_the_topic_waits_a_stop() {
    let repo = Repo::new("ask-flag");
    topic_file(&repo, "a", "settled");
    fs::write(repo.flag(), "").unwrap();
    assert_eq!(stop_in(&repo, CHAT), "clear\n");
    assert_eq!(stop_in(&repo, CHAT), "settle\n");
}

fn handover_file(repo: &Repo, age_secs: u64) {
    let file = fs::File::create(repo.tools().join("state/settle-handover.md")).unwrap();
    file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age_secs))
        .unwrap();
}

#[test]
fn a_settle_waits_while_an_earlier_clear_still_waits() {
    let repo = Repo::new("ask-handover");
    topic_file(&repo, "a", "settled");
    handover_file(&repo, 5);
    assert_eq!(stop_in(&repo, CHAT), "");
    fs::remove_file(repo.tools().join("state/settle-handover.md")).unwrap();
    assert_eq!(stop_in(&repo, CHAT), "settle\n");
}

#[test]
fn a_stale_handover_does_not_hold_a_settle_back() {
    let repo = Repo::new("ask-stale-handover");
    topic_file(&repo, "a", "settled");
    handover_file(&repo, 600);
    assert_eq!(stop_in(&repo, CHAT), "settle\n");
}

#[test]
fn a_clear_start_drops_the_flag_its_clear_used() {
    let repo = Repo::new("start-flag");
    fs::write(repo.flag(), "").unwrap();
    cleared(&repo, "s1", CHAT);
    assert!(!repo.flag().exists());
    fs::write(repo.flag(), "").unwrap();
    let hook = serde_json::json!({ "source": "startup", "session_title": "pr-watch-dev" });
    started(&repo, &hook);
    assert!(repo.flag().exists());
}

#[test]
fn two_settled_topics_ask_at_each_stop() {
    let repo = Repo::new("ask-two");
    topic_file(&repo, "a", "settled");
    topic_file(&repo, "b", "settled, high (a block)");
    for _ in 0..3 {
        assert_eq!(stop_in(&repo, CHAT), "settle\n");
    }
}

#[test]
fn a_topic_settled_again_is_asked_again() {
    let repo = Repo::new("ask-again");
    topic_file(&repo, "a", "settled");
    assert_eq!(stop_in(&repo, CHAT), "settle\n");
    topic_file(&repo, "a", "open");
    assert_eq!(stop_in(&repo, CHAT), "");
    topic_file(&repo, "a", "settled");
    assert_eq!(stop_in(&repo, CHAT), "settle\n");
}

#[test]
fn a_tab_of_another_name_or_none_is_never_asked() {
    let repo = Repo::new("ask-tab");
    topic_file(&repo, "a", "settled");
    assert_eq!(stop_in(&repo, Some("temp-worker-1")), "");
    assert_eq!(stop_in(&repo, None), "");
    assert_eq!(stop_in(&repo, CHAT), "settle\n");
}

#[test]
fn a_chat_with_only_a_session_id_is_found_by_its_transcript() {
    let repo = Repo::new("by-id");
    topic_file(&repo, "a", "settled");
    let dir = repo.0.join("home/.claude/projects/p");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("sid1.jsonl"),
        "{\"type\":\"custom-title\",\"customTitle\":\"pr-watch-dev\"}\n",
    )
    .unwrap();
    let by_id = |id: &str| {
        String::from_utf8_lossy(
            &repo
                .run("stop", &serde_json::json!({ "session_id": id }).to_string())
                .stdout,
        )
        .into_owned()
    };
    assert_eq!(by_id("other"), "");
    assert_eq!(by_id("sid1"), "settle\n");
}

#[test]
fn a_point_in_a_local_folder_is_found_in_the_dev_home() {
    let repo = Repo::new("home-point");
    let home = repo.0.join("home");
    fs::create_dir_all(repo.0.join("dev/board-window")).unwrap();
    fs::write(repo.0.join("dev/board-window/Cargo.toml"), "").unwrap();
    fs::create_dir_all(repo.0.join(".git")).unwrap();
    fs::create_dir_all(home.join("topics")).unwrap();
    fs::write(home.join("topics/t.md"), "# t\n").unwrap();
    std::env::set_var("PR_WATCH_DEV_HOME", &home);
    fs::create_dir_all(home.join("state")).unwrap();
    fs::remove_dir_all(repo.0.join("dev/state")).unwrap();
    for point in ["dev/topics/t.md", "~/.pr-watch-dev/topics/t.md"] {
        assert!(
            refusals(&settle(&[point], "", vec![]), &repo.0).is_empty(),
            "{point}"
        );
    }
    assert_eq!(
        refusals(&settle(&["dev/topics/none.md"], "", vec![]), &repo.0).len(),
        1
    );
}

#[test]
fn a_flag_owned_by_the_dock_is_left_to_the_dock() {
    let repo = Repo::new("dockflag");
    fs::write(repo.flag(), "pr-watch-dev-2").unwrap();
    let out = repo.run("stop", "");
    assert_eq!(out.stdout.as_slice(), &b""[..]);
    assert!(repo.flag().exists());
}

#[test]
fn a_topic_file_with_two_state_headings_is_refused_naming_the_file() {
    let repo = Repo::new("twostates");
    let file = repo.tools().join("topics/a.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "# a\n\n## State\n\nx\n\n## State\n\ny\n").unwrap();
    let said = refusals(&saving("a"), &repo.0);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("topics/a.md") && said[0].contains("## State"),
        "{said:?}"
    );
    fs::write(&file, "# a\n\n## State\n\nx\n").unwrap();
    assert_eq!(refusals(&saving("a"), &repo.0), Vec::<String>::new());
}

fn saved(repo: &Repo, s: &Settle) -> (Option<i32>, String) {
    let out = repo.run("save", &serde_json::to_string(s).unwrap());
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).trim_end().to_string(),
    )
}

#[test]
fn an_open_topic_with_a_state_over_200_characters_refuses_the_save() {
    let repo = Repo::new("longstate");
    topic_file(&repo, "a", "open");
    for (word, filler) in [("open ", "ä"), ("asking ", "→")] {
        let state = |chars: usize| format!("{word}{}", filler.repeat(chars - word.len()));
        topic_file(&repo, "b", &format!("{}. Opened: 2026-12-17", state(201)));
        assert_eq!(
            saved(&repo, &saving("a")),
            (
                Some(1),
                "b.md: its State line has 201 characters, at most 200: say what is open now, git and the chat logs keep the history".to_string()
            )
        );
        assert!(!repo.flag().exists());
        topic_file(&repo, "b", &format!("{}. Opened: 2026-12-17", state(200)));
        assert_eq!(saved(&repo, &saving("a")).0, Some(0));
        fs::remove_file(repo.flag()).unwrap();
    }
}

#[test]
fn the_saved_topics_own_long_state_is_refused_only_while_it_stays_open() {
    let repo = Repo::new("ownlongstate");
    topic_file(&repo, "a", &format!("open {}", "x".repeat(3_528)));
    let mut s = saving("a");
    let said = refusals(&s, &repo.0);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("a.md: its State line has 3,533 characters"));
    s.done = true;
    assert_eq!(refusals(&s, &repo.0), Vec::<String>::new());
}

fn block_file(repo: &Repo, chars: usize, after: &str) {
    let head = "## State\n\n";
    let filler = "→".repeat(chars - head.len() - 1);
    fs::create_dir_all(repo.tools().join("topics")).unwrap();
    fs::write(
        repo.tools().join("topics/a.md"),
        format!("# a\n\nA topic.\nState: open\n\n{head}{filler}\n{after}"),
    )
    .unwrap();
}

#[test]
fn a_state_block_over_6000_characters_refuses_the_save_of_an_open_topic() {
    let repo = Repo::new("longblock");
    let mut s = saving("a");
    for after in ["", "## Dig\n\nfacts\n"] {
        block_file(&repo, 6_001, after);
        assert_eq!(
            saved(&repo, &s),
            (
                Some(1),
                "a.md: its State block has 6,001 characters, at most 6,000: keep what is in flight, what waits and for whom, and the next step".to_string()
            )
        );
        block_file(&repo, 6_000, after);
        assert_eq!(refusals(&s, &repo.0), Vec::<String>::new());
    }
    block_file(&repo, 6_001, "");
    s.done = true;
    assert_eq!(saved(&repo, &s).0, Some(0));
    assert!(!repo.tools().join("topics/a.md").exists());
}

#[test]
fn a_long_dig_after_a_short_state_block_is_no_refusal() {
    let repo = Repo::new("longdig");
    block_file(&repo, 100, &format!("## Dig\n\n{}\n", "x".repeat(20_000)));
    assert_eq!(refusals(&saving("a"), &repo.0), Vec::<String>::new());
}
