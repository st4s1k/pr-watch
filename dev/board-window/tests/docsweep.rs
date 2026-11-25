// The daily docs sweep's record and its queue item in Rust (src/cmds/docsweep/): begin, drift, picture and queue, in made-up clones with a
// bare origin in temp folders, nothing of this Mac's read or written. They were runner/ts/tests/docsweepqueue.test.mjs. Dropped with
// their node: two notes written at once (update_record's lock keeps both).
#[path = "common/queueworld.rs"]
mod queueworld;
use prw_dev::cmds::docsweep::sweep::{
    docs_day, start, sweep_prompt, Releases, SweepWorld, DOCS_SWEEP,
};
use prw_dev::cmds::told::Told;
use prw_dev::cmds::{docsweep, queueadd, queuedir};
use prw_dev::control::Tmux;
use prw_dev::queue::text::text_of;
use prw_dev::reader::jobclock;
use queueworld::*;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::fs;
use std::path::Path;

const DAY: u64 = jobclock::DAY as u64;
const WEEK: u64 = jobclock::WEEK as u64;
const CARDS: &str = "# Cards\n\nPress **Check** to look again.\n\n![The cards](cards.png)\n\n<img src=\"cards-open.png\" width=\"400\">\n\n![Gone](gone.png) and `![a ticket's file](attachment/content/123)`\n";
const CARDS_PAGE: &str = "docs/using/cards/README.md";
const WAITS: &str = "is not retaken: no picture tool runs since the Python app went (ee1e77342), and none is drawn by hand. It waits for a Rust-app picture shooter.";

/// The head of a PNG of that size: all the size's reader looks at
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    out.extend(b"IHDR");
    out.extend(width.to_be_bytes());
    out.extend(height.to_be_bytes());
    out
}

fn file(clone: &Path, name: &str, data: &[u8]) {
    let path = clone.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

/// What is in the clone goes to origin's main under the tag
fn release(w: &World, tag: &str) {
    git(&w.clone, &["add", "-A"]);
    git(&w.clone, &["commit", "-q", "--allow-empty", "-m", tag]);
    git(&w.clone, &["push", "-q", "origin", "main"]);
    git(&w.clone, &["tag", tag]);
}

/// A clone with its pages and pictures on origin's main, tagged v1.3.1, its queue made
fn sweeping(name: &str) -> World {
    let w = ready(&format!("docsweep-{name}"));
    file(
        &w.clone,
        "README.md",
        b"# PR Watch\n\n![The dashboard](docs/using/dashboard.png)\n",
    );
    file(&w.clone, CARDS_PAGE, CARDS.as_bytes());
    file(&w.clone, "docs/using/cards/cards.png", &png(40, 20));
    file(&w.clone, "docs/using/cards/cards-open.png", &png(30, 12));
    file(&w.clone, "docs/using/dashboard.png", &png(64, 32));
    file(
        &w.clone,
        "dev/devboard/README.md",
        b"# The dev board\n\n![The board](board.png)\n",
    );
    file(&w.clone, "dev/devboard/board.png", &png(20, 10));
    release(&w, "v1.3.1");
    w
}

/// `docsweep <args>`, which must end well: what it printed
fn sweep(w: &World, args: &[&str]) -> String {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let Told { code, out, err } = docsweep::run_on(&w.q, &args);
    assert_eq!(code, 0, "{args:?}: {out}{err}");
    out.trim().to_string()
}

fn drift(w: &World, page: &str, old: &str, new: &str) -> String {
    sweep(w, &["drift", page, old, new, "v1.3.1"])
}

/// (id, text) of the items in the lane's queue folder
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

/// `text` queued in the app's queue folder, then parked when `park`: what waits for the sweep to see
fn queued(w: &World, name: &str, text: &str, park: bool) {
    let path = w.tmp.join(format!("{name}.txt"));
    fs::write(&path, text).unwrap();
    let added = queueadd::add_on(
        &w.q,
        &[
            name.to_string(),
            path.display().to_string(),
            "--force".to_string(),
            "--lane".to_string(),
            "app".to_string(),
        ],
    );
    assert_eq!(added.code, 0, "{name}: {}", added.err);
    if park {
        queuedir::run_on(&w.q, &["park", "app", name, "waits"].map(String::from)).unwrap();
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
    ); // afresh
    sweep(&w, &["queue", "--unfinished"]); // cut by the usage limit
    release(&w, "v1.4.1");
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.3.1", "upto": "v1.4.1"}"#
    ); // the same from again
    sweep(&w, &["queue"]);
    assert_eq!(
        sweep(&w, &["begin"]),
        r#"{"from": "v1.4.1", "upto": "v1.4.1"}"#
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
    assert_eq!(ids(&w, "app"), vec!["docs-sweep"]);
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
        text.contains(
            "Confirmed: the maintainer, 2026-10-13: \"dont forget a docs sweep periodically"
        ),
        "{text}"
    );
    assert_eq!(
        (&record(&w)["queued"], &record(&w)["finished"]),
        (&json!([CARDS_PAGE]), &json!(true))
    );
    assert_eq!(last(&w), format!("added: Docs sweep: {CARDS_PAGE}.")); // on origin
    assert_eq!(
        git(&w.clone, &["status", "--short", "--", "README.md", "docs"]),
        ""
    ); // no page changed
}

#[test]
fn pictures_of_a_drifted_page_are_listed_at_their_size() {
    let w = sweeping("pictures");
    sweep(&w, &["begin"]);
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    sweep(&w, &["queue"]);
    let text = only(&w, "app");
    assert!(
        text.contains(&format!(
            "- The picture docs/using/cards/cards.png (40 × 20 px) {WAITS}\n"
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "- The picture docs/using/cards/cards-open.png (30 × 12 px) {WAITS}\n"
        )),
        "{text}"
    );
    for not in ["dashboard.png", "gone.png", "attachment"] {
        assert!(!text.contains(not), "{not}: {text}"); // another page's, a missing file, a link in code
    }
    let alone = sweeping("picture-alone");
    sweep(&alone, &["begin"]);
    assert_eq!(
        sweep(
            &alone,
            &["picture", "README.md", "docs/using/dashboard.png", "v1.3.1"]
        ),
        "picture to re-shoot on README.md: docs/using/dashboard.png"
    );
    sweep(&alone, &["queue"]);
    let text = only(&alone, "app");
    assert!(
        text.starts_with("**Docs sweep: README.md.** *(S · docs)*\n"),
        "{text}"
    );
    assert!(text.contains(&format!("  - The picture docs/using/dashboard.png (64 × 32 px, its look changed in v1.3.1) {WAITS}")), "{text}");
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
    let text = only(&w, "app"); // one item, a bullet per page, its drifts under it
    assert!(
        text.starts_with(&format!(
            "**Docs sweep: README.md, {CARDS_PAGE}.** *(S · docs)*\n"
        )),
        "{text}"
    );
    assert!(text.contains("\n- README.md\n  - It still says Check; it is Check now since v1.3.1.\n  - It still says five tabs; it is six tabs since v1.3.0.\n  - The picture docs/using/dashboard.png (64 × 32 px) is not retaken: no picture tool"), "{text}");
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
    sweep(
        &w,
        &[
            "picture",
            "dev/devboard/README.md",
            "dev/devboard/board.png",
            "v1.3.1",
        ],
    );
    assert_eq!(sweep(&w, &["queue"]), "nothing drifted"); // off the named list: neither its drift nor its pictures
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
    assert_eq!(ids(&w, "tools"), vec!["docs-sweep-tools"]);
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
Change only what drifted; the page's other words stay.\nConfirmed: the maintainer, 2026-10-13: \"dont forget a docs sweep periodically to keep \"\nConfirmed: the maintainer, 2026-10-20: \"fold them\"\n";
    queued(&w, "docs-sweep-old", old, false);
    sweep(&w, &["begin"]);
    drift(&w, CARDS_PAGE, "Press Check", "Check now");
    drift(&w, "README.md", "other", "new"); // waits already: left
    assert_eq!(
        sweep(&w, &["queue"]),
        format!("1 queued: {CARDS_PAGE} · 1 already queued: README.md")
    );
    assert_eq!(ids(&w, "app"), vec!["docs-sweep"]); // the old pair went out, the new one holds both
    assert!(!w.q.pairs.root.join("items/docs-sweep-old.md").exists());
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
    assert!(text.contains("\"fold them\""), "{text}"); // a maintainer line stays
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
                vec!["docs-cards"]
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
    assert!(ids(&w, "app").is_empty());
    assert_eq!(record(&w)["queued"], json!([]));
    sweep(&w, &["begin"]);
    assert_eq!(
        drift(&w, &format!("./{CARDS_PAGE}"), "Press Check", "Check now"),
        format!("drift on {CARDS_PAGE}")
    );
    let whole = format!("{}/README.md", w.clone.display());
    assert_eq!(
        sweep(
            &w,
            &["picture", &whole, "./docs/using/dashboard.png", "v1.3.1"]
        ),
        "picture to re-shoot on README.md: docs/using/dashboard.png"
    );
    drift(&w, "README.md", "Check", "Check now");
    assert_eq!(
        sweep(&w, &["queue"]),
        format!("2 queued: {CARDS_PAGE}, README.md")
    );
    assert_eq!(
        only(&w, "app")
            .matches("The picture docs/using/dashboard.png")
            .count(),
        1
    );
    let Told { code, err, .. } =
        docsweep::run_on(&w.q, &["drift".to_string(), "README.md".to_string()]);
    assert!(
        code == 1 && err.starts_with("usage: prw-dev run docsweep begin [<upto>] | drift "),
        "{code} {err}"
    );
}

#[test]
fn a_refused_add_puts_the_old_sweep_item_back() {
    let w = sweeping("refused");
    let content = json!({"kind": "docs", "content": ["items/docs-sweep-old.md", "items/docs-sweep-old-2.md"]});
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
        "- README.md\n  - It still says Check; it is Check now since v1.3.1.\n",
    )
    .unwrap();
    fs::write(
        w.q.pairs.root.join("items/docs-sweep-old-2.md"),
        "A second part.\n",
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
    assert_eq!(ids(&w, "app"), vec!["docs-sweep-old"]); // the old one stays, every file of it
    assert_eq!(
        fs::read(w.q.pairs.root.join("app/docs-sweep-old.json")).unwrap(),
        before
    );
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/docs-sweep-old-2.md")).unwrap(),
        "A second part.\n"
    );
    assert!(
        fs::read_to_string(w.q.pairs.root.join("items/docs-sweep-old.md"))
            .unwrap()
            .starts_with("- README.md\n")
    );
}

// The sweep session itself (src/cmds/docsweep/sweep.rs) on a made-up world: every page once a week, marked as begun before
// its session, its two queue.log lines, no session when nothing was released. They were runner/ts/tests/docsweep.test.mjs.

/// A made-up sweep world: the last sweep of every page (none: never), the releases begin finds, how the
/// session ended; each step it took, in order
struct Day {
    all_ago: Option<u64>,
    from: &'static str,
    result: &'static str,
    steps: Vec<String>,
    task: String,
}

fn day() -> Day {
    Day {
        all_ago: Some(2 * DAY),
        from: "v1.2.0",
        result: "READY docs",
        steps: vec![],
        task: String::new(),
    }
}

impl SweepWorld for Day {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn repo(&self) -> String {
        "/r".into()
    }
    fn all_ago(&mut self) -> Option<u64> {
        self.all_ago
    }
    fn swept(&mut self, all: bool) {
        self.steps
            .push(if all { "swept all" } else { "swept" }.into());
    }
    fn begin(&mut self, upto: &str) -> Releases {
        self.steps.push(if upto.is_empty() {
            "begin".to_string()
        } else {
            format!("begin {upto}")
        });
        Releases {
            from: self.from.into(),
            upto: if upto.is_empty() { "v1.3.1" } else { upto }.into(),
        }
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
        self.task = task.into();
        self.result.into()
    }
    fn say(&mut self, line: &str) {
        self.steps.push(format!("say {line}"));
    }
}

#[test]
fn a_day_after_the_last_sweep_runs_one_session_then_queues() {
    let mut w = day();
    assert!(docs_day(&mut w, ""));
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
    );
    assert_eq!(w.task, task);
    for words in [
        "the changes after v1.2.0 up to v1.3.1, git -C /r log --oneline v1.2.0..origin/main",
        "git -C /r log --oneline v1.2.0..origin/main",
        "README.md",
        "docs/",
        "tourchapters.js",
        "How it works",
        "dev/ticketboard/ticketboard/README.md",
        "dev/specs/devboard.md",
        "dev/runner/charter.md",
        "/t/board-window/target/release/prw-dev run docsweep drift <page> \"<what it still says, a few words>\" \"<what is true now",
        "/t/board-window/target/release/prw-dev run docsweep picture <page> ",
        "never edit a file, commit, push or queue",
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
        docs_day(&mut cut, "");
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
        assert!(!docs_day(&mut w, ""), "{result}");
    }
    assert!(docs_day(&mut day(), ""));
}

#[test]
fn an_upto_given_is_the_one_begin_gets() {
    let mut w = day();
    assert!(docs_day(&mut w, "abc123"));
    assert_eq!(w.steps[..2], ["swept", "begin abc123"]);
    assert!(w.task.contains("the changes after v1.2.0 up to abc123"));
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
    assert!(docs_day(&mut w, ""));
    assert_eq!(
        w.steps,
        [
            "swept",
            "begin",
            "say docs sweep: nothing released since v1.3.1",
            "queue"
        ]
    ); // the record is closed
}

#[test]
fn every_page_once_a_week_or_with_no_last_sweep() {
    for all_ago in [None, Some(WEEK), Some(WEEK + 60)] {
        let mut w = day();
        w.all_ago = all_ago;
        docs_day(&mut w, "");
        assert_eq!(
            w.steps[..3],
            [
                "swept all",
                "begin",
                "say docs sweep: the weekly read of every page"
            ],
            "{all_ago:?}"
        );
        assert!(w
            .task
            .contains("This is the weekly sweep: read every page below, whatever shipped."));
    }
    let mut daily = day();
    daily.all_ago = Some(WEEK - 60);
    docs_day(&mut daily, "");
    assert_eq!(daily.steps[0], "swept");
    assert!(!daily.task.contains("weekly"));

    let mut first = day(); // no last sweep to start from: every page, though the weekly one was recent
    first.from = "";
    docs_day(&mut first, "");
    assert_eq!(first.steps[0], "swept");
    assert!(first.task.contains("This is the weekly sweep"));
}

/// A made-up tmux: the sessions that run, each start it was asked for
struct Panes {
    runs: bool,
    started: RefCell<Vec<(String, String)>>,
}

impl Tmux for Panes {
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
        start(Path::new("/t"), &idle, &mut |line| said.push(line.into())),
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
        start(Path::new("/t"), &busy, &mut |line| said.push(line.into())),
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
    sweep(&w, &["queue"]); // finished
    release(&w, "v1.3.2"); // the release commit is the child of the swept sha
    let said = sweep(&w, &["begin"]); // Run now: the newest release is that child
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
    let said = sweep(&w, &["begin", &child]); // a named point: a real change
    assert_eq!(said, format!(r#"{{"from": "{sha}", "upto": "{child}"}}"#));
}
