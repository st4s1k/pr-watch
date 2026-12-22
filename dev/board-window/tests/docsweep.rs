use crate::queueworld;
use prw_dev::cmds::docsweep::sweep::{
    all_pages, docs_day, full_batches, real, start, sweep_prompt, Releases, SweepWorld, DOCS_SWEEP,
};
use prw_dev::cmds::told::Told;
use prw_dev::cmds::{docsweep, queueadd, queuedir};
use prw_dev::control::SessionHost;
use prw_dev::queue::text::text_of;
use prw_dev::session::End;
use queueworld::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::path::Path;

const CARDS: &str = "# Cards\n\nPress **Check** to look again.\n\n![The cards](cards.png)\n";
const CARDS_PAGE: &str = "docs/using/cards/README.md";

fn file(clone: &Path, name: &str, data: &[u8]) {
    let path = clone.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

fn release(w: &World, tag: &str) {
    git(&w.clone, &["add", "-A"]);
    git(&w.clone, &["commit", "-q", "--allow-empty", "-m", tag]);
    git(&w.clone, &["push", "-q", "origin", "main"]);
    git(&w.clone, &["tag", tag]);
}

fn sweeping(name: &str) -> World {
    let w = ready(&format!("docsweep-{name}"));
    file(
        &w.clone,
        "README.md",
        b"# PR Watch\n\n![The dashboard](docs/using/dashboard.png)\n",
    );
    file(&w.clone, CARDS_PAGE, CARDS.as_bytes());
    release(&w, "v1.3.1");
    w
}

fn sweep(w: &World, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(std::string::ToString::to_string).collect();
    let Told { code, out, err } = docsweep::run_on(&w.q, &args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out.trim().to_string()
}

fn drift(w: &World, page: &str, old: &str, new: &str) -> String {
    sweep(w, &["drift", page, old, new, "v1.3.1"])
}

fn items(w: &World, lane: &str) -> Vec<(String, String)> {
    w.q.pairs
        .in_dir(lane)
        .into_iter()
        .map(|i| (i.id.clone(), text_of(&i, &w.q.pairs.md(&i))))
        .collect()
}

fn ids(w: &World, lane: &str) -> Vec<String> {
    items(w, lane).into_iter().map(|(id, _)| id).collect()
}

fn only(w: &World, lane: &str) -> String {
    let found = items(w, lane);
    assert_eq!(found.len(), 1, "{found:?}");
    found[0].1.clone()
}

fn queued(w: &World, name: &str, text: &str, park: bool) {
    let path = w.tmp.join(format!("{name}.txt"));
    fs::write(&path, text).unwrap();
    let added = queueadd::add_on(
        &w.q,
        &[
            path.display().to_string(),
            "--force".to_string(),
            "--lane".to_string(),
            "app".to_string(),
        ],
    );
    assert_eq!(added.code, 0, "{name}: {}", added.err);
    if park {
        let (_, id) = added.added.unwrap();
        queuedir::run_on(&w.q, &["park", "app", &id, "waits"].map(String::from)).unwrap();
    }
}

fn record(w: &World) -> Value {
    serde_json::from_str(&fs::read_to_string(w.q.tools.join("state/docsweep.json")).unwrap())
        .unwrap()
}

#[test]
fn begin_starts_from_the_last_finished_sweep() {
    let w = sweeping("begin");
    assert_eq!(sweep(&w, &["begin"]), r#"{"from": "", "upto": "v1.3.1"}"#);
    sweep(&w, &["queue"]);
    release(&w, "v1.4.0");
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.3.1", "upto": "v1.4.0"}"#
    );
    assert_eq!(
        (&record(&w)["drifts"], &record(&w)["finished"]),
        (&json!([]), &json!(false))
    );
    sweep(&w, &["queue", "--unfinished"]);
    release(&w, "v1.4.1");
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.3.1", "upto": "v1.4.1"}"#
    );
    sweep(&w, &["queue"]);
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.4.1", "upto": "v1.4.1"}"#
    );
}

#[test]
fn the_real_begin_answers_none_when_the_record_cannot_be_written() {
    let w = sweeping("begin-fails");
    fs::create_dir_all(w.q.tools.join("state/docsweep.json")).unwrap();
    assert_eq!(real(&w.q).begin(false), None);
    let told = docsweep::run_on(&w.q, &["begin".to_string()]);
    assert_eq!((told.code, told.out.as_str()), (1, ""));
}

#[test]
fn the_real_begin_of_a_first_sweep_is_some() {
    let w = sweeping("begin-first");
    assert_eq!(
        real(&w.q).begin(false),
        Some(Releases {
            from: String::new(),
            upto: "v1.3.1".into()
        })
    );
}

#[test]
fn a_drift_queues_one_item_for_its_page() {
    let w = sweeping("one");
    sweep(&w, &["begin"]);
    assert_eq!(
        drift(&w, CARDS_PAGE, "Press Check", "Check now"),
        format!("drift on {CARDS_PAGE}")
    );
    assert_eq!(sweep(&w, &["queue"]), format!("1 queued: {CARDS_PAGE}"));
    assert_eq!(
        ids(&w, "app"),
        vec!["docs-sweep-docs-using-cards-readme-md"]
    );
    let text = only(&w, "app");
    assert!(
        text.starts_with(&format!("**Docs sweep: {CARDS_PAGE}.** *(S · docs)*\n")),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "\n- {CARDS_PAGE}\n  - It still says Press Check; it is Check now since v1.3.1.\n"
        )),
        "{text}"
    );
    assert!(
        text.contains("Confirmed: the maintainer, 2026-10-13: periodic docs sweeps"),
        "{text}"
    );
    assert_eq!(
        (&record(&w)["queued"], &record(&w)["finished"]),
        (&json!([CARDS_PAGE]), &json!(true))
    );
    assert_eq!(last(&w), format!("added: Docs sweep: {CARDS_PAGE}."));
    assert_eq!(
        git(&w.clone, &["status", "--short", "--", "README.md", "docs"]),
        ""
    );
}

#[test]
fn a_sweep_item_has_no_picture_line() {
    let w = sweeping("no-picture");
    sweep(&w, &["begin"]);
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    sweep(&w, &["queue"]);
    let text = only(&w, "app");
    for not in ["The picture", ".png", "picture shooter"] {
        assert!(!text.contains(not), "{not}: {text}");
    }
}

#[test]
fn five_pages_make_one_m_item() {
    let w = sweeping("bundle");
    sweep(&w, &["begin"]);
    drift(&w, "README.md", "Check", "Check now");
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    sweep(
        &w,
        &["drift", "README.md", "five tabs", "six tabs", "v1.3.0"],
    );
    assert_eq!(
        sweep(&w, &["queue"]),
        format!("2 queued: README.md, {CARDS_PAGE}")
    );
    let text = only(&w, "app");
    assert!(
        text.starts_with(&format!(
            "**Docs sweep: README.md, {CARDS_PAGE}.** *(S · docs)*\n"
        )),
        "{text}"
    );
    assert!(text.contains("\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n  - It still says five tabs; it is six tabs since v1.3.0.\n"), "{text}");
    assert!(
        text.contains("these pages no longer matching the app."),
        "{text}"
    );
    assert_eq!(
        text.matches("Confirmed: the maintainer, 2026-10-13")
            .count(),
        1
    );
    let many = sweeping("many");
    sweep(&many, &["begin"]);
    for n in 0..5 {
        drift(&many, &format!("docs/p{n}.md"), "old", "new");
    }
    sweep(&many, &["queue"]);
    assert!(only(&many, "app").starts_with("**Docs sweep: docs/p0.md, docs/p1.md, docs/p2.md, docs/p3.md, docs/p4.md.** *(M · docs)*\n"));
}

#[test]
fn a_dev_page_goes_to_tools_only_when_named() {
    let w = sweeping("dev");
    sweep(&w, &["begin"]);
    drift(
        &w,
        "./dev/devboard/README.md",
        "the Gate box",
        "the Gate room",
    );
    assert_eq!(sweep(&w, &["queue"]), "nothing drifted");
    assert!(ids(&w, "app").is_empty() && ids(&w, "tools").is_empty());
    sweep(&w, &["begin"]);
    drift(
        &w,
        "docs/development/dev-tools.md",
        "per-runner dropdowns",
        "one SETTINGS table",
    );
    drift(&w, "dev/specs/cardtop-proposal.html", "a", "b");
    drift(&w, "README.md", "Check", "Check now");
    assert_eq!(
        sweep(&w, &["queue"]),
        "2 queued: docs/development/dev-tools.md, README.md"
    );
    assert!(only(&w, "app").starts_with("**Docs sweep: README.md.** *(S · docs)*\n"));
    assert_eq!(
        ids(&w, "tools"),
        vec!["docs-sweep-docs-development-dev-tools-md"]
    );
    let tools = only(&w, "tools");
    assert!(
        tools.starts_with("**Docs sweep: docs/development/dev-tools.md.** *(S · docs)*\n"),
        "{tools}"
    );
    assert!(
        !tools.contains("cardtop") && !tools.contains("- README.md\n"),
        "{tools}"
    );
}

#[test]
fn new_pages_fold_into_the_waiting_sweep_item() {
    let w = sweeping("fold-queue");
    let old = "**Docs sweep: README.md.** *(S · docs)*\nThe docs sweep of 2026-10-19 found these pages no longer match the app.\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n\
Change only what drifted; the page's other words stay.\nConfirmed: the maintainer, 2026-10-13: periodic docs sweeps keep docs and images up to date\nConfirmed: the maintainer, 2026-10-20: fold them\n";
    queued(&w, "docs-sweep-old", old, false);
    sweep(&w, &["begin"]);
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    drift(&w, "README.md", "other", "new");
    assert_eq!(
        sweep(&w, &["queue"]),
        format!("1 queued: {CARDS_PAGE} · 1 already queued: README.md")
    );
    assert_eq!(
        ids(&w, "app"),
        vec!["docs-sweep-readme-md-docs-using-cards-re"]
    );
    assert!(!w
        .q
        .pairs
        .root
        .join("items/docs-sweep-readme-md.md")
        .exists());
    let text = only(&w, "app");
    assert!(
        text.starts_with(&format!(
            "**Docs sweep: README.md, {CARDS_PAGE}.** *(S · docs)*\n"
        )),
        "{text}"
    );
    assert!(
        text.contains("\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n"),
        "{text}"
    );
    assert!(!text.contains("it is new since"), "{text}");
    assert!(
        text.contains(&format!("\n- {CARDS_PAGE}\n  - It still says Press Check;")),
        "{text}"
    );
    assert!(
        text.contains("Confirmed: the maintainer, 2026-10-20: fold them"),
        "{text}"
    );
    assert_eq!(
        text.matches("Confirmed: the maintainer, 2026-10-13")
            .count(),
        1
    );
}

#[test]
fn a_page_whose_sweep_item_waits_is_left() {
    let waits = format!(
        "**{CARDS_PAGE} still says Press Check; it is Check now since v1.3.1.** *(S · docs)* x\n"
    );
    for place in ["queue", "parked"] {
        let w = sweeping(&format!("waits-{place}"));
        queued(&w, "docs-cards", &waits, place == "parked");
        sweep(&w, &["begin"]);
        drift(&w, CARDS_PAGE, "Press Check", "Check now");
        assert_eq!(
            sweep(&w, &["queue"]),
            format!("0 queued · 1 already queued: {CARDS_PAGE}"),
            "{place}"
        );
        assert_eq!(
            ids(&w, "app"),
            if place == "queue" {
                vec!["docs-using-cards-readme-md-still-says-pr"]
            } else {
                vec![]
            },
            "{place}"
        );
        assert_eq!(record(&w)["waiting"], json!([CARDS_PAGE]), "{place}");
    }
}

#[test]
fn paths_are_tidied_and_nothing_drifted_says_so() {
    let w = sweeping("tidy");
    sweep(&w, &["begin"]);
    assert_eq!(sweep(&w, &["queue"]), "nothing drifted");
    assert_eq!(ids(&w, "app"), Vec::<String>::new());
    assert_eq!(record(&w)["queued"], json!([]));
    sweep(&w, &["begin"]);
    assert_eq!(
        drift(&w, &format!("./{CARDS_PAGE}"), "Press Check", "Check now"),
        format!("drift on {CARDS_PAGE}")
    );
    let whole = format!("{}/README.md", w.clone.display());
    assert_eq!(
        drift(&w, &whole, "Check", "Check now"),
        "drift on README.md"
    );
    assert_eq!(
        sweep(&w, &["queue"]),
        format!("2 queued: {CARDS_PAGE}, README.md")
    );
    let Told { code, err, .. } =
        docsweep::run_on(&w.q, &["drift".to_string(), "README.md".to_string()]);
    assert!(
        code == 1
            && err.starts_with("usage: prw-dev run docsweep begin [--full | <upto>] | drift "),
        "{code} {err}"
    );
}

#[test]
fn a_refused_add_puts_the_old_sweep_item_back() {
    let w = sweeping("refused");
    let content = json!({"kind": "docs"});
    put(
        &w.q,
        "queued",
        "app",
        "docs-sweep-old",
        "Docs sweep: README.md.",
        content,
        false,
    );
    fs::write(
        w.q.pairs.root.join("items/docs-sweep-old.md"),
        "- README.md\n  - It still says Check; it is Check now since v1.3.1.\n\nPart 2\n\nA second part.\n",
    )
    .unwrap();
    assert!(w.q.branch.save("added: docs-sweep-old"));
    let before = fs::read(w.q.pairs.root.join("app/docs-sweep-old.json")).unwrap();
    fs::write(
        w.q.tools.join("sessions"),
        "a file where the folder goes: the new item cannot be written",
    )
    .unwrap();
    sweep(&w, &["begin"]);
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    let said = sweep(&w, &["queue"]);
    assert!(
        said.starts_with(&format!("0 queued · 1 not queued: {CARDS_PAGE} (")),
        "{said}"
    );
    assert_eq!(record(&w)["failed"][0]["page"], json!(CARDS_PAGE));
    assert_eq!(ids(&w, "app"), vec!["docs-sweep-old"]);
    assert_eq!(
        fs::read(w.q.pairs.root.join("app/docs-sweep-old.json")).unwrap(),
        before
    );
    let md = fs::read_to_string(w.q.pairs.root.join("items/docs-sweep-old.md")).unwrap();
    assert!(
        md.starts_with("- README.md\n") && md.contains("Part 2\n\nA second part.\n"),
        "{md}"
    );
}

struct Day {
    from: &'static str,
    begin_fails: bool,
    result: &'static str,
    results: Vec<&'static str>,
    steps: Vec<String>,
    tasks: Vec<String>,
}

fn day() -> Day {
    Day {
        from: "v1.2.0",
        begin_fails: false,
        result: "READY docs",
        results: vec![],
        steps: vec![],
        tasks: vec![],
    }
}

impl SweepWorld for Day {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn repo(&self) -> String {
        "/r".into()
    }
    fn swept(&mut self, all: bool) {
        self.steps
            .push(if all { "swept all" } else { "swept" }.into());
    }
    fn begin(&mut self, _full: bool) -> Option<Releases> {
        self.steps.push("begin".into());
        (!self.begin_fails).then(|| Releases {
            from: self.from.into(),
            upto: "v1.3.1".into(),
        })
    }
    fn queue(&mut self, finished: bool) -> String {
        self.steps.push(
            if finished {
                "queue"
            } else {
                "queue unfinished"
            }
            .into(),
        );
        "1 queued: README.md".into()
    }
    fn session(&mut self, task: &str, label: &str) -> String {
        self.steps.push(format!("session {label}"));
        let idx = self.tasks.len();
        self.tasks.push(task.into());
        self.results.get(idx).copied().unwrap_or(self.result).into()
    }
    fn say(&mut self, line: &str) {
        self.steps.push(format!("say {line}"));
    }
    fn stopped(&mut self, why: &str) {
        self.steps.push(format!("stopped {why}"));
    }
}

#[test]
fn a_day_after_the_last_sweep_runs_one_session_then_queues() {
    let mut w = day();
    assert!(docs_day(&mut w, false));
    assert_eq!(
        w.steps,
        [
            "swept",
            "begin",
            "say docs sweep: the pages the releases after v1.2.0 touched",
            "session docsweep",
            "queue",
            "say docs sweep: 1 queued: README.md"
        ]
    );
    let task = sweep_prompt(
        "/t",
        "/r",
        false,
        &Releases {
            from: "v1.2.0".into(),
            upto: "v1.3.1".into(),
        },
        &all_pages(),
    );
    assert_eq!(w.tasks, std::slice::from_ref(&task));
    for words in [
        "release sweep (v1.2.0..v1.3.1)",
        "git -C /r log --oneline v1.2.0..origin/main",
        "git -C /r diff --stat v1.2.0 origin/main",
        "Batch git show and git grep calls per turn",
        "README.md",
        "docs/using/",
        "docs/configuration/",
        "docs/install/README.md",
        "docs/reviews/README.md",
        "docs/troubleshooting/README.md",
        "docs/how-it-works/",
        "skills-prw/*/",
        "How it works",
        "docs/development/README.md",
        "dev/ticketboard/ticketboard/README.md",
        "dev/specs/devboard.md",
        "dev/runner/charter.md",
        "/t/board-window/target/release/prw-dev run docsweep drift <page> \"<old, few words>\" \"<now, few words>\" <vX.Y.Z>",
        "never edit, commit, push, or queue",
    ] {
        assert!(task.contains(words), "{words}");
    }
    assert!(
        !task.contains("dev/devboard/README.md") && !task.contains("dev/specs/cardtop"),
        "only the named dev pages"
    );
    assert!(task.ends_with("End with exactly one last line: READY docs, or FAILED docs · <why>."));

    for result in ["FAILED docs · no network", ""] {
        let mut cut = day();
        cut.result = result;
        docs_day(&mut cut, false);
        assert_eq!(
            cut.steps[cut.steps.len() - 2..],
            ["queue unfinished", "say docs sweep: 1 queued: README.md"],
            "{result}"
        );
    }
}

#[test]
fn a_session_not_ready_is_not_finished() {
    for result in ["FAILED docs · no network", ""] {
        let mut w = day();
        w.result = result;
        assert!(!docs_day(&mut w, false), "{result}");
    }
    assert!(docs_day(&mut day(), false));
}

#[test]
fn a_session_that_waits_for_a_source_marks_the_record_and_queues_nothing() {
    let mut w = day();
    w.result = End::WAITS;
    assert!(!docs_day(&mut w, false));
    assert_eq!(
        w.steps,
        [
            "swept",
            "begin",
            "say docs sweep: the pages the releases after v1.2.0 touched",
            "session docsweep",
            "stopped no source has room",
            "say docs sweep: not run, no source has room",
        ]
    );
}

#[test]
fn a_stopped_sweep_keeps_its_from_and_begin_clears_the_mark() {
    let w = sweeping("stopped");
    sweep(&w, &["begin"]);
    sweep(&w, &["queue"]);
    release(&w, "v1.3.2");
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.3.1", "upto": "v1.3.2"}"#
    );
    sweep(&w, &["stopped", "no source has room"]);
    let marked = record(&w);
    assert_eq!(marked["stopped"], "no source has room");
    assert_eq!(marked["finished"], false);
    assert_eq!(marked["from"], "v1.3.1");
    release(&w, "v1.3.3");
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.3.1", "upto": "v1.3.3"}"#
    );
    let cleared = record(&w);
    assert!(cleared.get("stopped").is_none(), "{cleared}");
    assert_eq!(cleared["from"], "v1.3.1");
}

#[test]
fn begin_with_an_upto_keeps_it() {
    let w = sweeping("begin-upto");
    assert_eq!(
        sweep(&w, &["begin", "abc123"]),
        r#"{"from": "", "upto": "abc123"}"#
    );
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "", "upto": "v1.3.1"}"#,
        "no upto: the newest release"
    );
}

#[test]
fn nothing_released_runs_no_session() {
    let mut w = day();
    w.from = "v1.3.1";
    assert!(docs_day(&mut w, false));
    assert_eq!(
        w.steps,
        [
            "swept",
            "begin",
            "say docs sweep: nothing released since v1.3.1",
            "queue"
        ]
    );
}

#[test]
fn a_begin_that_failed_runs_no_session() {
    for (full, swept) in [(false, "swept"), (true, "swept all")] {
        let mut w = day();
        w.begin_fails = true;
        assert!(!docs_day(&mut w, full), "{:?}", w.steps);
        assert_eq!(
            w.steps,
            [
                swept,
                "begin",
                "say docs sweep: not run, its record could not be started"
            ]
        );
        assert_eq!(w.tasks, Vec::<String>::new());
    }
}

#[test]
fn a_full_sweep_reads_every_page_under_its_own_label() {
    let mut w = day();
    assert!(docs_day(&mut w, true));
    assert_eq!(
        w.steps,
        [
            "swept all",
            "begin",
            "say docs sweep: the daily read of every page",
            "session docsfull",
            "session docsfull",
            "session docsfull",
            "session docsfull",
            "queue",
            "say docs sweep: 1 queued: README.md"
        ]
    );
    let batches = full_batches();
    assert_eq!(w.tasks.len(), batches.len());
    for (task, batch) in w.tasks.iter().zip(&batches) {
        assert!(
            task.contains(
                "Mode: daily full sweep batch; read every page in Scope, whatever shipped."
            ),
            "{task}"
        );
        assert!(
            task.contains("Batch git show and git grep calls per turn"),
            "{task}"
        );
        assert!(task.contains(&format!("Scope: {batch}.")), "{task}");
    }
    assert!(
        w.tasks[0].contains("README.md")
            && w.tasks[0].contains("docs/README.md")
            && w.tasks[0].contains("docs/using/")
            && !w.tasks[0].contains("docs/configuration/")
            && !w.tasks[0].contains("skills-prw/")
            && !w.tasks[0].contains("dev/specs/devboard.md")
    );
    assert!(
        w.tasks[1].contains("docs/configuration/")
            && !w.tasks[1].contains("docs/using/")
            && !w.tasks[1].contains("skills-prw/")
            && !w.tasks[1].contains("dev/specs/devboard.md")
    );
    assert!(
        w.tasks[2].contains("docs/install/README.md")
            && w.tasks[2].contains("docs/reviews/README.md")
            && w.tasks[2].contains("docs/troubleshooting/README.md")
            && w.tasks[2].contains("docs/how-it-works/")
            && w.tasks[2].contains("skills-prw/*/")
            && !w.tasks[2].contains("docs/using/")
            && !w.tasks[2].contains("docs/configuration/")
            && !w.tasks[2].contains("dev/specs/devboard.md")
    );
    assert!(
        w.tasks[3].contains("docs/development/dev-tools.md")
            && w.tasks[3].contains("dev/specs/devboard.md")
            && w.tasks[3].contains("docs/development/README.md")
            && w.tasks[3].contains("dev/ticketboard/ticketboard/README.md")
            && !w.tasks[3].contains("docs/using/")
            && !w.tasks[3].contains("docs/configuration/")
            && !w.tasks[3].contains("skills-prw/")
    );

    let mut first = day();
    first.from = "";
    docs_day(&mut first, false);
    assert_eq!(first.steps[0], "swept");
    assert_eq!(
        &first.steps[3..7],
        [
            "session docsfull",
            "session docsfull",
            "session docsfull",
            "session docsfull",
        ]
    );
}

#[test]
fn a_full_sweep_marks_unfinished_when_any_batch_fails() {
    let mut w = day();
    w.results = vec![
        "READY docs",
        "FAILED docs · timeout",
        "READY docs",
        "READY docs",
    ];
    assert!(!docs_day(&mut w, true));
    assert_eq!(w.tasks.len(), 4);
    assert_eq!(
        w.steps[w.steps.len() - 2..],
        ["queue unfinished", "say docs sweep: 1 queued: README.md"]
    );
}

#[test]
fn a_full_sweep_stops_early_when_a_batch_waits_for_a_source() {
    let mut w = day();
    w.results = vec!["READY docs", End::WAITS, "READY docs", "READY docs"];
    assert!(!docs_day(&mut w, true));
    assert_eq!(w.tasks.len(), 2);
    assert_eq!(
        w.steps,
        [
            "swept all",
            "begin",
            "say docs sweep: the daily read of every page",
            "session docsfull",
            "session docsfull",
            "stopped no source has room",
            "say docs sweep: not run, no source has room",
        ]
    );
}

#[test]
fn begin_full_marks_the_record() {
    let w = sweeping("begin-full");
    sweep(&w, &["begin", "--full"]);
    assert_eq!(record(&w)["full"], true);
    sweep(&w, &["begin"]);
    assert_eq!(record(&w)["full"], false);
}

struct Panes {
    runs: bool,
    started: RefCell<Vec<(String, String)>>,
}

impl SessionHost for Panes {
    fn has(&self, name: &str) -> bool {
        self.runs && name == DOCS_SWEEP
    }
    fn start(&self, name: &str, command: &str) {
        self.started
            .borrow_mut()
            .push((name.into(), command.into()));
    }
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        if self.runs {
            vec![DOCS_SWEEP.to_string()]
        } else {
            vec![]
        }
    }
}

#[test]
fn start_runs_one_tmux_session_and_none_beside_it() {
    let mut said: Vec<String> = vec![];
    let idle = Panes {
        runs: false,
        started: RefCell::new(vec![]),
    };
    assert_eq!(
        start(
            Path::new("/t"),
            &idle,
            &mut |line| said.push(line.into()),
            false
        ),
        "started pr-watch-docs-sweep"
    );
    assert_eq!(
        *idle.started.borrow(),
        [(
            "pr-watch-docs-sweep".to_string(),
            "/t/board-window/target/release/prw-dev run docsweep run".to_string()
        )]
    );
    assert_eq!(said, ["watchdog: started pr-watch-docs-sweep"]);

    let busy = Panes {
        runs: true,
        started: RefCell::new(vec![]),
    };
    assert_eq!(
        start(
            Path::new("/t"),
            &busy,
            &mut |line| said.push(line.into()),
            false
        ),
        "pr-watch-docs-sweep is already running"
    );
    assert!(busy.started.borrow().is_empty());
    assert_eq!(said.len(), 1);
}

#[test]
fn a_release_sweep_up_to_a_sha_leaves_nothing_new_for_a_run_now_after_the_release() {
    let w = sweeping("sha-then-release");
    let sha = git(&w.clone, &["rev-parse", "HEAD"]);
    sweep(&w, &["begin", &sha]);
    sweep(&w, &["queue"]);
    release(&w, "v1.3.2");
    let said = sweep(&w, &["begin"]);
    assert_eq!(said, format!(r#"{{"from": "{sha}", "upto": "{sha}"}}"#));
}

#[test]
fn a_named_point_one_commit_after_the_last_sweep_is_not_the_same_point() {
    let w = sweeping("child-named");
    let sha = git(&w.clone, &["rev-parse", "HEAD"]);
    sweep(&w, &["begin", &sha]);
    sweep(&w, &["queue"]);
    release(&w, "v1.3.2");
    let child = git(&w.clone, &["rev-parse", "HEAD"]);
    let said = sweep(&w, &["begin", &child]);
    assert_eq!(said, format!(r#"{{"from": "{sha}", "upto": "{child}"}}"#));
}

#[test]
fn rewrite_item_skips_duplicate_sweep_and_item_keeps_scannable_rule() {
    let w = sweeping("rewrite-skip");
    let rewrite = "**Rewrite docs/using/README.md into a scannable <250-line page** *(M · docs)*\nConfirmed: the maintainer, 2026-12-15: approved\n";
    queued(
        &w,
        "rewrite-docs-using-readme-md-into-a-scan",
        rewrite,
        false,
    );
    sweep(&w, &["begin"]);
    drift(&w, "docs/using/README.md", "old", "new");
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    assert_eq!(
        sweep(&w, &["queue"]),
        format!("1 queued: {CARDS_PAGE} · 1 already queued: docs/using/README.md")
    );
    let text = std::fs::read_to_string(
        w.q.pairs
            .root
            .join("items/docs-sweep-docs-using-cards-readme-md.md"),
    )
    .unwrap();
    assert!(text.contains("under 250 visible lines"), "{text}");
}
