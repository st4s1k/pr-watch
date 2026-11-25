// The Errors card, read by the window from real files in a temp tools folder: state/errors.json, the bug runner's lines of
// queue.log (given as lines), the item files, and a temp git repo for the fixes that landed on main (the read in Rust,
// part 10). What it cannot read is red where the card would show it and counted in the header, never a calm card.
mod common;
use common::saved;
use common::{ago, at, commit_files, drawn_from, fold, git, tag_head, texts_and_dots, Tools, WIDE};
use jiff::tz::TimeZone;
use prw_dev::reader::errors::{self, Errors, Status};
use prw_dev::reader::{Kept, Moment};
use prw_dev::Board;
use serde_json::{json, Value};

const ID: &str = "aaaaaaaaaaaa";
/// The day the logs below are of, and a record taken long before any commit a test makes
const TAKEN: &str = "2026-10-31T09:00:10";
const OLD: &str = "2026-10-01T09:00:10";

/// 2026-10-31 12:00, this Mac's time
fn now() -> jiff::Zoned {
    at("2026-10-31 12:00").to_zoned(TimeZone::system())
}

/// A record the triage decided: its kind and title, taken at `taken` and decided five minutes later (`at` set)
fn record(id: &str, kind: &str, title: &str, taken: &str) -> Value {
    json!({"id": id, "severity": "warning", "source": "reported by fix-x", "message": format!("{id} failed"),
        "link": "https://x/y/pull/1", "failingSince": "2026-10-31T08:00:00", "taken": taken, "untaken": null,
        "outcome": {"kind": kind, "text": title, "title": title, "at": "2026-10-31T09:05:00"}})
}

/// The Errors read from the store and these lines of 2026-10-31 (a queue.log that is there)
fn read(t: &Tools, store: &[Value], log: &[&str]) -> Result<Errors, String> {
    t.file("state/errors.json", &json!(store).to_string());
    let mut kept = Kept::default();
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let lines: Vec<String> = log.iter().map(|l| format!("2026-10-31 {l}")).collect();
    errors::read(&mut kept, t.path(), &lines, true, &now()).map_err(|why| why.to_string())
}

/// The words painted inside a card
fn words_in(h: &common::H, key: &str) -> Vec<common::Text> {
    let frame = common::card(h, key).frame;
    texts_and_dots(h)
        .0
        .into_iter()
        .filter(|x| frame.contains(x.rect.center()))
        .collect()
}

fn status(t: &Tools, store: &[Value], log: &[&str]) -> Status {
    read(t, store, log).unwrap().rows[0].status.clone()
}

/// A repo above the tools folder with one commit, and origin/main at it
fn main_with(t: &Tools, subject: &str) -> String {
    let sha = commit_files(t, subject, &[("a.txt", subject)]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    sha
}

#[test]
fn followed_through_the_bug_runners_lines() {
    let t = Tools::new("followed");
    let store = [record(ID, "bug", "Fix the thing.", TAKEN)];
    let start = "09:05 [bugs] start: Fix the thing.";
    let ready = "09:20 [bugs]   build session: READY abc1234";
    assert_eq!(
        status(&t, &store, &[]),
        Status::Queued,
        "taken, nothing of the bug runner yet"
    );
    assert_eq!(status(&t, &store, &[start]), Status::Building);
    assert_eq!(status(&t, &store, &[start, ready]), Status::Shipping);
    // a release of main after the push: the bug runner's own line names the tag
    let got = status(
        &t,
        &store,
        &[start, ready, "09:30 [bugs]   released v1.2.3"],
    );
    assert_eq!(got, Status::Fixed("v1.2.3".into()));
    assert_eq!(got.words(), "fixed in v1.2.3");
    assert!(got.finished());
    // pushed, then main's own release line holds it
    let pushed = [start, ready, "09:30 [bugs]   nothing to release"];
    assert_eq!(status(&t, &store, &pushed), Status::Pushed);
    let later = [pushed.as_slice(), &["09:50   released v1.2.4"]].concat();
    assert_eq!(status(&t, &store, &later), Status::Fixed("v1.2.4".into()));
    // the usual path: the bug runner's push line, then another job's release line without the [bugs] prefix
    let pushed_to_main = [start, ready, "09:25 [bugs]   pushed abc1234 to main"];
    assert_eq!(status(&t, &store, &pushed_to_main), Status::Pushed);
    let released = [pushed_to_main.as_slice(), &["09:50   released v1.2.5"]].concat();
    assert_eq!(
        status(&t, &store, &released),
        Status::Fixed("v1.2.5".into())
    );
    // a stop or no progress sends a build back to the list; a parked line parks it
    assert_eq!(
        status(
            &t,
            &store,
            &[start, "09:10 [bugs] no progress on Fix the thing."]
        ),
        Status::Queued
    );
    assert_eq!(
        status(&t, &store, &[start, "09:10 [bugs] stopping: usage"]),
        Status::Queued
    );
    let parked = status(
        &t,
        &store,
        &[start, "09:10 [bugs]   parked \"Fix the thing.\": needs you"],
    );
    assert_eq!((parked.clone(), parked.finished()), (Status::Parked, true));
    // lines before the record was taken, and another runner's, do not count
    assert_eq!(
        status(&t, &store, &["08:00 [bugs] start: Fix the thing."]),
        Status::Queued
    );
    assert_eq!(
        status(&t, &store, &["09:05 [tools] start: Fix the thing."]),
        Status::Queued
    );
    // a record the triage did not queue is done; one not decided yet is being looked at, one given back waits
    let note = record(ID, "network", "Network drop", TAKEN);
    let done = status(&t, &[note], &[]);
    assert_eq!((done.clone(), done.finished()), (Status::Done, true));
    let mut open = record(ID, "bug", "x", TAKEN);
    open["outcome"] = Value::Null;
    assert_eq!(status(&t, &[open.clone()], &[]).words(), "being looked at");
    open["untaken"] = json!("2026-10-31T09:10:00");
    assert_eq!(status(&t, &[open], &[]).words(), "again in the next batch");
}

#[test]
fn a_row_says_when_newest_first_and_the_counts() {
    let t = Tools::new("rows");
    main_with(&t, "First"); // a git that answers, and the bug still in its queue
    t.item(
        "bugs",
        "fix",
        json!({"title": "Fix the thing.", "lane": "bugs"}),
    );
    let mut older = record(
        "bbbbbbbbbbbb",
        "network",
        "Network drop",
        "2026-10-30T09:00:10",
    );
    older["failingSince"] = json!("2026-10-30T08:00:00");
    older["outcome"]["at"] = json!("2026-10-30T09:05:00");
    let mut handled = record(ID, "bug", "Fix the thing.", TAKEN);
    handled["outcome"]["at"] = json!("2026-10-31T09:05:00");
    let got = read(&t, &[older, handled], &[]).unwrap();
    let ids: Vec<_> = got.rows.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, [ID, "bbbbbbbbbbbb"], "newest first");
    assert_eq!(
        (got.rows[0].when.as_str(), got.rows[1].when.as_str()),
        ("08:00", "yesterday 08:00")
    );
    // handled today: decided today; in progress: not finished; done: finished
    assert_eq!(
        (
            got.counts.handled_today,
            got.counts.in_progress,
            got.counts.done,
            got.counts.came_back
        ),
        (1, 1, 1, 0)
    );
    assert!(!got.none_yet && got.bad.is_empty());
}

#[test]
fn a_commit_with_its_title_is_fixed_in_the_first_tag_holding_it() {
    let t = Tools::new("landed");
    let store = [record(ID, "bug", "Fix the thing.", OLD)];
    for (id, title) in [
        ("fix", "Fix the thing."),
        ("another", "Another title entirely"),
        ("yet", "Yet another title"),
    ] {
        t.item("bugs", id, json!({"title": title, "lane": "bugs"})); // still queued: only main's commits can end them
    }
    main_with(&t, "First");
    // no commit of the title yet: it stays queued
    assert_eq!(status(&t, &store, &[]), Status::Queued);
    // the title as a subject, closing full stop or none: fixed, and no tag holds it yet
    commit_files(&t, "Fix the thing", &[("b.txt", "b")]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    let got = status(&t, &store, &[]);
    assert_eq!(
        (got.clone(), got.words().as_str()),
        (Status::Unreleased, "fixed, not released yet")
    );
    assert!(got.finished());
    // the first tag that holds it, not a later one
    tag_head(&t, "v1.2.4");
    commit_files(&t, "Another", &[("c.txt", "c")]);
    tag_head(&t, "v1.2.5");
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert_eq!(status(&t, &store, &[]), Status::Fixed("v1.2.4".into()));
    // a commit under another title that names the record (whole) fixes it too; a longer id does not
    let named = [record("cccccccccccc", "bug", "Another title entirely", OLD)];
    assert_eq!(
        status(&t, &named, &[]),
        Status::Queued,
        "no commit names it yet"
    );
    commit_files(&t, "Rewrite the pipe", &[("d.txt", "d")]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &[
            "commit",
            "-q",
            "--amend",
            "-m",
            "Rewrite the pipe\n\nError cccccccccccc, again",
        ],
    );
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    assert_eq!(status(&t, &named, &[]), Status::Unreleased);
    let longer = [record("ccccccccccc", "bug", "Yet another title", OLD)];
    assert_eq!(
        status(&t, &longer, &[]),
        Status::Queued,
        "ccccccccccc is not cccccccccccc"
    );
    // a commit from before the record was taken is not its fix
    let late = [record(ID, "bug", "Fix the thing.", "2999-01-01T00:00:00")];
    assert_eq!(status(&t, &late, &[]), Status::Queued);
}

#[test]
fn a_queued_item_gone_from_every_folder_is_dropped() {
    let t = Tools::new("dropped");
    main_with(&t, "First");
    let store = [record(ID, "bug", "Gone item.", OLD)];
    let got = status(&t, &store, &[]);
    assert_eq!(
        (got.clone(), got.finished()),
        (Status::Dropped, true),
        "no folder holds it"
    );
    // still queued: by its title, its spaces and closing full stops as they fall
    t.item(
        "bugs",
        "gone-item",
        json!({"title": "Gone   item", "lane": "bugs"}),
    );
    assert_eq!(status(&t, &store, &[]), Status::Queued);
    std::fs::remove_file(t.path().join("queue/bugs/gone-item.json")).unwrap();
    // parked under a new title that names the record in its text
    t.item("parked/bugs", "other", json!({"title": "Another title.", "lane": "bugs", "parked": {"at": "2026-10-30 10:00", "why": "x"}}));
    assert_eq!(status(&t, &store, &[]), Status::Dropped);
    t.file("queue/items/other.md", &format!("Why: Error {ID} again.\n"));
    assert_eq!(status(&t, &store, &[]), Status::Queued);
    std::fs::remove_file(t.path().join("queue/parked/bugs/other.json")).unwrap();
    // an item file that cannot be read could be this one: not dropped, and said
    t.file("queue/bugs/broken.json", "{ not json");
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(got.rows[0].status, Status::Queued);
    assert!(
        got.bad
            .iter()
            .any(|l| l.starts_with("Errors:") && l.contains("broken.json")),
        "{:?}",
        got.bad
    );
}

#[test]
fn came_back_counts_7_days_only() {
    let t = Tools::new("cameback");
    let back = |id: &str, at: &str| {
        let mut r = record(id, "back", &format!("Back {id}"), TAKEN);
        r["outcome"]["at"] = json!(at);
        r["outcome"]["fixedIn"] = json!("v1.2.0");
        r
    };
    let store = [
        back("dddddddddddd", "2026-10-25T10:00:00"),
        back("eeeeeeeeeeee", "2026-10-23T10:00:00"),
    ];
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(
        got.counts.came_back, 1,
        "6 days ago counts, 8 days ago does not"
    );
    let outcome = got
        .rows
        .iter()
        .find(|r| r.id == "dddddddddddd")
        .unwrap()
        .outcome
        .clone()
        .unwrap();
    assert_eq!(
        (outcome.kind, outcome.fixed_in.as_str()),
        (Ok(errors::Kind::Back), "v1.2.0")
    );
}

#[test]
fn a_kind_banana_is_red_and_counted() {
    let t = Tools::new("banana");
    let store = [record(ID, "banana", "Whatever", TAKEN)];
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(got.rows[0].status, Status::Unknown);
    assert_eq!(got.rows[0].status.words(), "unknown");
    assert_eq!(
        got.rows[0].outcome.as_ref().unwrap().kind,
        Err("banana".to_string())
    );
    let why = format!("Error {ID}: kind \"banana\" is not one the triage gives");
    assert_eq!(got.bad, std::slice::from_ref(&why));
    // the header counts it; the card says it in red and does not call the error done
    t.file("state/errors.json", &json!(store).to_string());
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    assert!(
        made["unread"].as_array().unwrap().iter().any(|l| *l == why),
        "{:?}",
        made["unread"]
    );
    let mut r = saved();
    r["errors"] = made["errors"].clone();
    let mut h = drawn_from(Board::new(r), WIDE);
    let head = words_in(&h, "ERRORS");
    let n = head
        .iter()
        .position(|x| x.words == "not read")
        .expect("the head says not read");
    assert!(
        head[n - 1].words == "1" && head[n - 1].colour == prw_dev::theme::RED,
        "its count is red"
    );
    fold(&mut h, "Errors");
    let texts = words_in(&h, "ERRORS");
    let red = texts
        .iter()
        .find(|x| x.words == why)
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_dev::theme::RED);
}

#[test]
fn an_errors_json_that_is_no_json_is_red_not_0_counts() {
    let t = Tools::new("nojson");
    t.file("state/errors.json", "{ not json");
    let err = errors::read(&mut Kept::default(), t.path(), &[], true, &now())
        .unwrap_err()
        .to_string();
    assert!(err.starts_with("state/errors.json is not JSON"), "{err}");
    t.file("state/errors.json", r#"{"id": "x"}"#);
    let err = errors::read(&mut Kept::default(), t.path(), &[], true, &now())
        .unwrap_err()
        .to_string();
    assert_eq!(err, "state/errors.json is not a list");
    // the overlay counts it for the header, the card shows the reason and no 0 counts
    t.file("state/errors.json", "{ not json");
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    let unread = made["unread"].as_array().unwrap();
    assert!(
        unread.iter().any(|l| l
            .as_str()
            .unwrap()
            .starts_with("Errors: state/errors.json is not JSON")),
        "{unread:?}"
    );
    let mut r = saved();
    r["errors"] = made["errors"].clone();
    let mut h = drawn_from(Board::new(r), WIDE);
    let texts = words_in(&h, "ERRORS");
    assert!(
        !texts
            .iter()
            .any(|x| x.words.contains("handled today") || x.words.contains("in progress")),
        "a calm 0 is drawn"
    );
    assert!(
        texts
            .iter()
            .any(|x| x.words == "not read" && x.colour == prw_dev::theme::RED),
        "the head says so"
    );
    fold(&mut h, "Errors");
    let texts = words_in(&h, "ERRORS");
    let red = texts
        .iter()
        .find(|x| x.words.starts_with("state/errors.json is not JSON"))
        .expect("the reason is drawn");
    assert_eq!(red.colour, prw_dev::theme::RED);
}

#[test]
fn no_errors_json_is_no_errors_yet() {
    let t = Tools::new("noerrors");
    let got = errors::read(&mut Kept::default(), t.path(), &[], true, &now()).unwrap();
    assert!(got.none_yet && got.rows.is_empty() && got.bad.is_empty());
    let mut made = json!({});
    Moment::now(t.path()).overlay(&mut Kept::default(), &mut made);
    assert!(
        !made["unread"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().starts_with("Errors")),
        "{:?}",
        made["unread"]
    );
    let mut r = saved();
    r["errors"] = made["errors"].clone();
    let h = drawn_from(Board::new(r), WIDE);
    assert!(
        words_in(&h, "ERRORS")
            .iter()
            .any(|x| x.words == "No errors yet"),
        "said as such"
    );
}

#[test]
fn a_git_that_fails_and_a_log_that_is_gone_are_said_and_the_rows_stay() {
    // no commit in the temp repo: git cannot read origin/main
    let t = Tools::new("gitfails");
    let store = [record(ID, "bug", "Fix the thing.", OLD)];
    let got = read(&t, &store, &[]).unwrap();
    assert_eq!(
        got.rows[0].status,
        Status::Queued,
        "the row as the log has it"
    );
    assert!(
        got.bad.iter().any(|l| l.starts_with("Errors: ")),
        "{:?}",
        got.bad
    );
    // a queue.log that is gone: where the bug stands is not known
    t.file("state/errors.json", &json!(store).to_string());
    let got = errors::read(&mut Kept::default(), t.path(), &[], false, &now()).unwrap();
    assert_eq!(got.rows[0].status, Status::Unknown);
    assert!(
        got.bad
            .contains(&"Errors: queue.log is gone: where its bug stands is not known".to_string()),
        "{:?}",
        got.bad
    );
}

#[test]
fn clear_done_leaves_an_id_that_failed_again_and_goes_on() {
    let t = Tools::new("again");
    // the same record failed twice: the first entry was fixed (done), the newer is queued; the store clears every entry of an id,
    // so Clear done must not name the id while the newer one goes on
    let mut first = record(ID, "network", "Network drop", "2026-10-30T09:00:10");
    first["failingSince"] = json!("2026-10-30T08:00:00");
    let newer = record(ID, "bug", "Fix the thing.", TAKEN);
    let other = record("bbbbbbbbbbbb", "known", "Known", "2026-10-30T10:00:10");
    let got = read(&t, &[first, newer, other], &[]).unwrap();
    assert_eq!(got.finished(), ["bbbbbbbbbbbb"]);
    // and an id that is done in two entries is named once
    let twice = [
        record("cccccccccccc", "network", "a", TAKEN),
        record("cccccccccccc", "known", "b", "2026-10-30T09:00:10"),
    ];
    assert_eq!(read(&t, &twice, &[]).unwrap().finished(), ["cccccccccccc"]);
}

#[test]
fn a_tag_found_is_kept_for_the_next_read() {
    let t = Tools::new("tagkept");
    t.item(
        "bugs",
        "fix",
        json!({"title": "Fix the thing.", "lane": "bugs"}),
    );
    main_with(&t, "First");
    commit_files(&t, "Fix the thing", &[("b.txt", "b")]);
    tag_head(&t, "v1.2.4");
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    t.file(
        "state/errors.json",
        &json!([record(ID, "bug", "Fix the thing.", OLD)]).to_string(),
    );
    let mut kept = Kept::default();
    let now = now();
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let first = errors::read(&mut kept, t.path(), &[], true, &now).unwrap();
    assert_eq!(first.rows[0].status, Status::Fixed("v1.2.4".into()));
    // a tag that holds a commit never changes: the same Kept asks git no more (the tag is gone from git, and still said)
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["tag", "-d", "v1.2.4"],
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let again = errors::read(&mut kept, t.path(), &[], true, &now).unwrap();
    assert_eq!(again.rows[0].status, Status::Fixed("v1.2.4".into()));
    // a commit no tag holds yet is asked again
    let mut fresh = Kept::default();
    prw_dev::reader::landed::keep(&mut fresh, t.path());
    assert_eq!(
        errors::read(&mut fresh, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Unreleased
    );
}

#[test]
fn a_read_with_unchanged_main_spawns_no_git() {
    let t = Tools::new("nogit");
    t.item(
        "bugs",
        "fix",
        json!({"title": "Fix the thing.", "lane": "bugs"}),
    );
    main_with(&t, "First");
    commit_files(&t, "Fix the thing", &[("b.txt", "b")]);
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    t.file(
        "state/errors.json",
        &json!([record(ID, "bug", "Fix the thing.", OLD)]).to_string(),
    );
    let mut kept = Kept::default();
    let now = now();
    let before = prw_dev::reader::git_runs();
    assert_eq!(
        errors::read(&mut kept, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Queued
    );
    assert_eq!(
        prw_dev::reader::git_runs(),
        before,
        "landed's git calls run off the reader"
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let n = prw_dev::reader::git_runs();
    assert!(n > before);
    assert_eq!(
        errors::read(&mut kept, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Unreleased
    );
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "the reader reads state/.progress-landed.json, not git"
    );
    prw_dev::reader::landed::keep(&mut kept, t.path());
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "main did not move: no git spawned on the slow thread either"
    );
    git(
        t.path().parent().unwrap(),
        &ago(0),
        &["update-ref", "refs/heads/queue", "HEAD"],
    ); // a queue commit is not a move of main
    prw_dev::reader::landed::keep(&mut kept, t.path());
    assert_eq!(
        prw_dev::reader::git_runs(),
        n,
        "the queue moved, main did not: no git spawned"
    );
    tag_head(&t, "v1.2.4");
    prw_dev::reader::landed::keep(&mut kept, t.path());
    let after_tag = prw_dev::reader::git_runs();
    assert_eq!(
        errors::read(&mut kept, t.path(), &[], true, &now)
            .unwrap()
            .rows[0]
            .status,
        Status::Fixed("v1.2.4".into())
    );
    assert_eq!(
        prw_dev::reader::git_runs(),
        after_tag,
        "still no git on the reader after a ref move"
    );
}
