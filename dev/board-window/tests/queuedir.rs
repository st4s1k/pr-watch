// The queue folder's moves in Rust (src/queue/, src/cmds/queuedir.rs): made-up clones with a bare origin in temp folders, git on
// the real program, nothing of this Mac's read or written. They were runner/ts/tests/queuedirgit, queuedirmove and queuedirship.
use prw_dev::cmds::files::with_lock;
use prw_dev::cmds::queuedir;
use prw_dev::queue::moves::is_replaced;
use prw_dev::queue::pair::{to_json, write_item};
use prw_dev::queue::Queue;
use prw_dev::reader::items::{check, Item};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn queue_of(clone: &Path) -> Queue {
    let tools = clone.join("dev");
    fs::create_dir_all(tools.join("state")).unwrap();
    fs::write(tools.join("state/queue.log"), "").unwrap();
    Queue { root: tools.join("queue"), tools, repo: clone.to_path_buf(), git_bin: PathBuf::from("/usr/bin/git"), timeout: Duration::from_secs(60) }
}

fn identity(clone: &Path) {
    git(clone, &["config", "user.name", "t"]);
    git(clone, &["config", "user.email", "t@t"]);
}

struct World {
    tmp: PathBuf,
    origin: PathBuf,
    clone: PathBuf,
    q: Queue,
}

/// A clone on main with a bare origin, its dev/ pushed (the queue is not made yet)
fn world(name: &str) -> World {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("queuedir-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let tmp = fs::canonicalize(tmp).unwrap();
    let origin = tmp.join("origin.git");
    git(&tmp, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    let clone = tmp.join("clone");
    fs::create_dir_all(clone.join("dev")).unwrap();
    git(&clone, &["init", "-q", "-b", "main"]);
    identity(&clone);
    fs::write(clone.join("dev/work.md"), "# Tools queue\n").unwrap();
    fs::write(clone.join("dev/.gitignore"), "state/\n/queue/\ninbox/\n").unwrap();
    git(&clone, &["add", "-A"]);
    git(&clone, &["commit", "-q", "-m", "start"]);
    git(&clone, &["remote", "add", "origin", origin.to_str().unwrap()]);
    git(&clone, &["push", "-q", "-u", "origin", "main"]);
    let q = queue_of(&clone);
    World { tmp, origin, clone, q }
}

/// The same with its queue made
fn ready(name: &str) -> World {
    let w = world(name);
    assert!(w.q.ensure());
    w
}

/// Another Mac: a clone of the same origin
fn second(w: &World) -> Queue {
    let other = w.tmp.join("other");
    git(&w.tmp, &["clone", "-q", w.origin.to_str().unwrap(), "other"]);
    identity(&other);
    queue_of(&other)
}

fn call(q: &Queue, args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    queuedir::run_on(q, &args).expect("a verb of queuedir.rs")
}

/// An item of `lane` in `state`, its words and the commit that carries it (unless `commit` is false)
fn put(q: &Queue, state: &str, lane: &str, id: &str, title: &str, extra: Value, commit: bool) {
    let mut json = json!({"id": id, "title": title, "size": "S", "kind": "bug", "lane": lane, "content": [format!("items/{id}.md")], "queued": "2026-11-08 10:00"});
    for (key, value) in extra.as_object().unwrap() {
        json[key] = value.clone();
    }
    let item: Item = serde_json::from_value(json).unwrap();
    write_item(&q.root, state, &item).unwrap();
    fs::create_dir_all(q.root.join("items")).unwrap();
    fs::write(q.root.join(format!("items/{id}.md")), format!("Words of {title}\n")).unwrap();
    if commit {
        assert!(q.save(&format!("added: {id}")));
    }
}

fn add(q: &Queue, id: &str, title: &str) {
    put(q, "queued", "tools", id, title, json!({}), true);
}

fn last(w: &World) -> String {
    git(&w.origin, &["log", "-1", "--format=%s", "queue"])
}

fn on_origin(w: &World) -> Vec<String> {
    git(&w.origin, &["ls-tree", "-r", "--name-only", "queue"]).lines().map(String::from).collect()
}

fn files(q: &Queue, sub: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(q.root.join(sub)).map(|d| d.filter_map(|e| Some(e.ok()?.file_name().into_string().ok()?)).collect()).unwrap_or_default();
    names.sort();
    names
}

fn json_of(q: &Queue, rel: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(q.root.join(rel)).unwrap()).unwrap()
}

fn log(q: &Queue) -> String {
    fs::read_to_string(q.tools.join("state/queue.log")).unwrap()
}

/// A file as the newest done commit has it (the shipped commit after it took the item's files off the disk)
fn at_done(w: &World, rel: &str) -> String {
    let sha = git(&w.origin, &["log", "-1", "--format=%H", "--grep=^done: ", "queue"]);
    git(&w.origin, &["show", &format!("{sha}:{rel}")])
}

#[test]
fn to_json_writes_what_node_wrote() {
    let text = r#"{
  "id": "x",
  "title": "X.",
  "size": "M",
  "kind": "feature",
  "lane": "tools",
  "content": [
    "items/x.md",
    "items/x-2.md"
  ],
  "queued": "2026-11-08 10:00",
  "pinned": true,
  "retry": "no commit",
  "confirmed": [
    "yes"
  ],
  "waits": [
    "a wait"
  ],
  "needs": [
    "a",
    "b#2"
  ],
  "group": "g",
  "steps": [
    {
      "id": "s1",
      "title": "One",
      "content": [
        "items/x-2.md"
      ],
      "done": "abc1234"
    }
  ],
  "valuable": "worth it",
  "parked": {
    "at": "2026-11-08 11:00",
    "why": "a question"
  },
  "cut": {
    "at": "2026-11-08 12:00",
    "why": "old"
  },
  "done": {
    "sha": "abc1234",
    "version": "v1.2.3"
  },
  "vip": true
}
"#;
    let item = check(text, "tools/x.json", "tools").unwrap();
    assert_eq!(to_json(&item), text);
    let bare = check(r#"{"id":"y","title":"Y.","size":"S","kind":"bug","lane":"tools","content":["items/y.md"],"needs":[]}"#, "tools/y.json", "tools").unwrap();
    assert!(!to_json(&bare).contains("needs"), "an empty list is left out");
}

#[test]
fn ensure_makes_and_pushes_an_empty_branch() {
    let w = world("ensure-makes");
    let before = git(&w.clone, &["rev-parse", "main"]);
    assert_eq!(call(&w.q, &["ensure"]), Ok(String::new()));
    assert_eq!(git(&w.q.root, &["rev-parse", "--abbrev-ref", "HEAD"]), "queue"); // the worktree of branch queue
    assert_eq!(git(&w.origin, &["rev-parse", "--verify", "queue"]), git(&w.clone, &["rev-parse", "queue"]));
    assert!(on_origin(&w).is_empty()); // nothing in it yet
    assert_eq!(git(&w.clone, &["rev-parse", "main"]), before);
    assert_eq!(git(&w.origin, &["rev-parse", "main"]), before);
    assert!(!git(&w.clone, &["status", "--porcelain", "dev"]).contains("queue")); // main ignores dev/queue
    assert_eq!(call(&w.q, &["ensure"]), Ok(String::new())); // again: nothing to do
}

#[test]
fn ensure_takes_origins_branch() {
    let w = ready("ensure-takes");
    add(&w.q, "first", "First one.");
    let other = second(&w);
    assert_eq!(call(&other, &["ensure"]), Ok(String::new()));
    assert_eq!(files(&other, "tools"), vec!["first.json"]);
}

#[test]
fn done_moves_the_pair_in_one_commit() {
    let w = ready("done-moves");
    add(&w.q, "one", "One thing.");
    assert_eq!(call(&w.q, &["done", "tools", "One thing.", "abc1234"]), Ok(String::new()));
    assert!(files(&w.q, "tools").is_empty());
    let done: Value = serde_json::from_str(&at_done(&w, "done/tools/one.json")).unwrap();
    assert_eq!(done["done"], json!({"sha": "abc1234"}));
    assert_eq!(at_done(&w, "items/one.md"), "Words of One thing."); // the words untouched in the done commit
    assert_eq!(git(&w.origin, &["log", "-2", "--format=%s", "queue"]), "shipped: One thing.\ndone: One thing. (abc1234)"); // two commits
    assert!(on_origin(&w).is_empty(), "its files left the branch");
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["done", "tools", "Two things.", "v1.2.3"]).is_ok()); // a release: its version
    let done: Value = serde_json::from_str(&at_done(&w, "done/tools/two.json")).unwrap();
    assert_eq!(done["done"], json!({"version": "v1.2.3"}));
}

#[test]
fn done_with_no_sha_is_refused() {
    let w = ready("done-no-sha");
    add(&w.q, "one", "One thing.");
    let before = git(&w.origin, &["rev-parse", "queue"]);
    let why = call(&w.q, &["done", "tools", "One thing.", "none"]).unwrap_err();
    assert_eq!(why.lines().count(), 1, "{why}");
    assert!(why.contains("\"none\""), "{why}");
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert!(!w.q.root.join("done").exists());
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
}

/// Tools items: a (to ship), b (needs a and its part 2), c (parked, needs a), d (later, needs a), e (needs a and x), f (a typo)
fn waiting_world(name: &str) -> World {
    let w = ready(name);
    put(&w.q, "queued", "tools", "a", "A.", json!({}), false);
    put(&w.q, "queued", "tools", "b", "B.", json!({"needs": ["a", "a#2"]}), false);
    put(&w.q, "parked", "tools", "c", "C.", json!({"needs": ["a"], "parked": {"at": "2026-11-08 11:00", "why": "waits"}}), false);
    put(&w.q, "later", "tools", "d", "D.", json!({"needs": ["a"], "valuable": "later"}), false);
    put(&w.q, "queued", "tools", "e", "E.", json!({"needs": ["a", "x"]}), false);
    put(&w.q, "queued", "tools", "f", "F.", json!({"needs": ["typo"]}), false);
    assert!(w.q.save("added by hand"));
    w
}

fn needs(q: &Queue, rel: &str) -> Vec<String> {
    json_of(q, rel)["needs"].as_array().map(|a| a.iter().map(|n| n.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

#[test]
fn shipped_frees_the_waiting_items() {
    let w = waiting_world("shipped-frees");
    assert!(call(&w.q, &["done", "tools", "a", "abc1234"]).is_ok());
    assert!(needs(&w.q, "tools/b.json").is_empty());
    assert_eq!(needs(&w.q, "tools/e.json"), vec!["x"]);
    assert_eq!(needs(&w.q, "tools/f.json"), vec!["typo"]);
    assert!(w.q.root.join("tools/c.json").exists(), "the parked item is queued");
    assert!(!w.q.root.join("parked/tools/c.json").exists());
    assert!(w.q.root.join("tools/d.json").exists(), "the later item is queued");
    assert!(needs(&w.q, "tools/c.json").is_empty());
    assert!(log(&w.q).contains("waits for A. done"));
    assert!(!w.q.root.join("done/tools/a.json").exists());
    assert!(!w.q.root.join("items/a.md").exists());
    assert_eq!(git(&w.q.root, &["log", "-1", "--format=%s"]), "shipped: A. · 2 back in the queue");
    let kept: Value = serde_json::from_str(&at_done(&w, "done/tools/a.json")).unwrap();
    assert_eq!(kept["done"], json!({"sha": "abc1234"}));
    assert!(kept.get("vip").is_none());
}

#[test]
fn a_vip_done_file_says_so_and_its_mark_goes() {
    let w = waiting_world("vip-done");
    let marks = w.q.tools.join("state/vip-tools.json");
    fs::write(&marks, r#"[{"item":"a","title":"A.","who":"you","at":"2026-11-08T10:00:00"}]"#).unwrap();
    assert!(call(&w.q, &["done", "tools", "a", "abc1234"]).is_ok());
    let kept: Value = serde_json::from_str(&at_done(&w, "done/tools/a.json")).unwrap();
    assert_eq!(kept["vip"], json!(true));
    assert!(!marks.exists(), "the mark is gone");
}

#[test]
fn a_listed_text_file_stays() {
    let w = waiting_world("listed-stays");
    put(&w.q, "queued", "tools", "g", "G.", json!({"content": ["items/a.md", "items/g.md"]}), false);
    fs::write(w.q.root.join("items/g.md"), "More.\n").unwrap();
    assert!(w.q.save("added by hand"));
    assert!(call(&w.q, &["done", "tools", "a", "abc1234"]).is_ok());
    assert!(w.q.root.join("items/a.md").exists());
}

#[test]
fn park_and_unpark() {
    let w = ready("park-unpark");
    put(&w.q, "queued", "tools", "one", "One thing.", json!({"queued": "2026-10-23 08:00"}), true);
    assert!(call(&w.q, &["park", "tools", "One thing.", "a question"]).is_ok());
    assert!(files(&w.q, "tools").is_empty());
    let parked = json_of(&w.q, "parked/tools/one.json");
    assert_eq!(parked["parked"]["why"], "a question");
    assert_eq!(parked["parked"]["at"].as_str().unwrap().len(), 16);
    assert_eq!(last(&w), "parked: One thing.");
    assert!(call(&w.q, &["unpark", "tools", "One thing."]).is_ok());
    let back = json_of(&w.q, "tools/one.json");
    assert!(back.get("parked").is_none());
    assert_eq!(back["title"], "One thing.");
    assert!(back["queued"].as_str().unwrap() > "2026-10-23 08:00", "the age starts again");
    assert!(log(&w.q).contains("tools: One thing.: parked → queued (unparked) by hand"));
    assert_eq!(on_origin(&w), vec!["items/one.md", "tools/one.json"]);
    assert_eq!(last(&w), "unparked: One thing.");
    assert!(call(&w.q, &["unpark", "tools", "Not there"]).is_err());
}

#[test]
fn retry_and_pin() {
    let w = ready("retry-pin");
    add(&w.q, "one", "One thing.");
    assert!(call(&w.q, &["retry", "tools", "One thing.", "no commit"]).is_ok());
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    let item = json_of(&w.q, "tools/one.json");
    assert_eq!((item["pinned"].clone(), item["retry"].clone()), (json!(true), json!("no commit")));
    assert_eq!(last(&w), "retry alone: One thing.");
    assert!(call(&w.q, &["park", "tools", "One thing.", "again"]).is_ok());
    assert!(call(&w.q, &["unpark", "tools", "One thing."]).is_ok());
    assert!(json_of(&w.q, "tools/one.json").get("retry").is_none());
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["pin", "tools", "Two things.", "refactor: 20 queued, none can build"]).is_ok());
    assert_eq!(json_of(&w.q, "tools/two.json")["pinned"], json!(true));
    assert!(json_of(&w.q, "tools/two.json").get("retry").is_none());
    assert_eq!(last(&w), "pinned: Two things.");
    assert!(log(&w.q).contains("queued → queued (pinned first: refactor: 20 queued, none can build) by hand"));
    let mut said = log(&w.q);
    said.push_str("2026-11-10 09:00 [tools] start: Two things.\n");
    fs::write(w.q.tools.join("state/queue.log"), said).unwrap();
    let why = call(&w.q, &["pin", "tools", "Two things.", "again"]).unwrap_err();
    assert!(why.contains("building now"), "{why}");
}

#[test]
fn later_and_queue_it() {
    let w = ready("later-queue-it");
    put(&w.q, "queued", "tools", "one", "One thing.", json!({"queued": "2026-10-23 08:00"}), true);
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["later", "tools", "One thing.", "a good idea"]).is_ok());
    assert_eq!(files(&w.q, "tools"), vec!["two.json"]);
    assert_eq!(json_of(&w.q, "later/tools/one.json")["valuable"], "a good idea");
    assert_eq!(last(&w), "later: One thing.");
    assert!(log(&w.q).contains("tools: One thing.: queued → later (a good idea) by hand"));
    assert!(call(&w.q, &["park", "tools", "Two things.", "a question"]).is_ok());
    assert!(call(&w.q, &["later", "tools", "Two things.", "a thought"]).is_ok());
    assert!(files(&w.q, "parked/tools").is_empty());
    assert!(json_of(&w.q, "later/tools/two.json").get("parked").is_none());
    assert!(log(&w.q).contains("tools: Two things.: parked → later (a thought) by hand"));
    assert!(call(&w.q, &["queue-it", "tools", "One thing."]).is_ok());
    assert_eq!(files(&w.q, "later/tools"), vec!["two.json"]);
    let back = json_of(&w.q, "tools/one.json");
    assert!(back["queued"].as_str().unwrap() > "2026-10-23 08:00", "a new queued time");
    assert_eq!(back["valuable"], "a good idea");
    assert_eq!(last(&w), "queued again: One thing.");
    assert!(log(&w.q).contains("tools: One thing.: later → queued (queued again) by hand"));
    assert!(call(&w.q, &["later", "tools", "Not there", "x"]).is_err());
    assert!(call(&w.q, &["queue-it", "tools", "Not there"]).is_err());
}

#[test]
fn drop_deletes_or_goes_to_later_or_leaves() {
    let w = ready("drop-three");
    add(&w.q, "one", "One thing.");
    assert!(call(&w.q, &["drop", "tools", "One thing.", "board polish"]).is_ok());
    assert!(on_origin(&w).is_empty());
    let said = log(&w.q);
    let sha = said.split("restore from ").nth(1).unwrap().split(')').next().unwrap();
    assert!(git(&w.q.root, &["show", &format!("{sha}:tools/one.json")]).contains("\"id\": \"one\""));
    assert_eq!(last(&w), "cut: One thing.");
    put(&w.q, "queued", "tools", "good", "Good idea.", json!({"valuable": "worth a look"}), true);
    assert!(call(&w.q, &["drop", "tools", "Good idea.", "not now"]).is_ok());
    assert_eq!(on_origin(&w), vec!["items/good.md", "later/tools/good.json"]);
    assert!(json_of(&w.q, "later/tools/good.json").get("cut").is_none());
    add(&w.q, "two", "Two things.");
    assert!(call(&w.q, &["drop", "tools", "Two things.", "folded into \"X\""]).is_ok()); // a fold leaves outright
    assert_eq!(on_origin(&w), vec!["items/good.md", "later/tools/good.json"]);
    let line = log(&w.q).lines().filter(|l| l.contains("Two things.")).map(String::from).collect::<Vec<_>>();
    assert_eq!(line.len(), 1);
    assert!(line[0].ends_with("queue folder: tools: Two things.: queued → gone (folded into \"X\") by hand"), "{}", line[0]);
}

#[test]
fn drop_not_in_git_is_refused() {
    let w = ready("drop-not-in-git");
    put(&w.q, "queued", "tools", "one", "One thing.", json!({}), false); // written, not committed
    let why = call(&w.q, &["drop", "tools", "One thing.", "board polish"]).unwrap_err();
    assert!(why.contains("tools/one.json: not in git yet, kept"), "{why}");
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert!(w.q.root.join("items/one.md").exists());
    assert!(log(&w.q).contains("   not queued: queue move: tools/one.json: not in git yet, kept"));
}

#[test]
fn drop_changed_since_commit_is_refused() {
    let w = ready("drop-changed");
    put(&w.q, "queued", "tools", "one", "One thing.", json!({"valuable": "worth a look"}), true);
    fs::write(w.q.root.join("items/one.md"), "Edited by hand.\n").unwrap();
    let why = call(&w.q, &["remove", "tools", "One thing.", "parked"]).unwrap_err();
    assert!(why.contains("tools/one.json: changed since the last commit, kept"), "{why}");
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert!(w.q.save("edited")); // the edit is committed
    assert!(call(&w.q, &["later", "tools", "One thing.", "idea"]).is_ok());
    assert!(call(&w.q, &["queue-it", "tools", "One thing."]).is_ok());
    assert!(call(&w.q, &["drop", "tools", "One thing.", "not now"]).is_ok());
    assert_eq!(files(&w.q, "later/tools"), vec!["one.json"]);
}

#[test]
fn remove_finds_queued_later_and_parked() {
    let w = ready("remove-finds");
    for (id, title) in [("one", "One thing."), ("two", "Two things."), ("three", "Three things.")] {
        add(&w.q, id, title);
    }
    assert!(call(&w.q, &["later", "tools", "Two things.", "idea"]).is_ok());
    assert!(call(&w.q, &["park", "tools", "Three things.", "a question"]).is_ok());
    for title in ["One thing.", "Two things.", "Three things."] {
        assert!(call(&w.q, &["remove", "tools", title, "parked"]).is_ok(), "{title}");
    }
    assert!(on_origin(&w).is_empty());
    assert_eq!(log(&w.q).lines().filter(|l| l.contains("→ gone")).count(), 3);
    assert_eq!(last(&w), "parked: Three things.");
}

#[test]
fn a_whole_name_beats_a_start() {
    let w = ready("whole-name");
    add(&w.q, "long", "Board polish two.");
    add(&w.q, "short", "Board polish.");
    assert!(call(&w.q, &["park", "tools", "Board polish.", "a question"]).is_ok());
    assert!(call(&w.q, &["later", "tools", "Board polish.", "idea"]).is_ok()); // the parked one, not the queued "Board polish two."
    assert_eq!(files(&w.q, "tools"), vec!["long.json"]);
    assert_eq!(files(&w.q, "later/tools"), vec!["short.json"]);
    assert!(call(&w.q, &["remove", "tools", "Board polish.", "shipped in abc1234"]).is_ok()); // another word, a later item: deleted
    assert!(files(&w.q, "later/tools").is_empty());
    assert_eq!(files(&w.q, "tools"), vec!["long.json"]);
}

fn refactor_item(w: &World) {
    put(&w.q, "queued", "refactor", "one", "One.", json!({"kind": "behaviour", "confirmed": ["yes"], "needs": ["other"], "queued": "2026-11-08 18:36"}), true);
}

#[test]
fn move_keeps_the_fields() {
    let w = ready("move-keeps");
    refactor_item(&w);
    assert!(call(&w.q, &["move", "refactor", "one", "app"]).is_ok());
    assert_eq!(on_origin(&w), vec!["app/one.json", "items/one.md"]);
    let got = json_of(&w.q, "app/one.json");
    assert_eq!(got["lane"], "app");
    assert_eq!(got["queued"], "2026-11-08 18:36");
    assert_eq!(got["needs"], json!(["other"]));
    assert_eq!(got["confirmed"], json!(["yes"]));
    assert_eq!(last(&w), "moved: One. (refactor to app)");
    assert!(log(&w.q).contains("refactor: One.: moved to the app lane by hand"));
}

#[test]
fn move_refuses_its_own_lane_and_a_taken_one() {
    let w = ready("move-refuses");
    refactor_item(&w);
    assert!(call(&w.q, &["move", "refactor", "one", "refactor"]).is_err());
    put(&w.q, "queued", "app", "one", "One again.", json!({}), true); // the lane it goes to has that id already
    let why = call(&w.q, &["move", "refactor", "one", "app"]).unwrap_err();
    assert!(why.contains("already there"), "{why}");
    assert_eq!(files(&w.q, "refactor"), vec!["one.json"]);
    assert!(call(&w.q, &["move", "app", "one", "nonsense"]).is_err());
}

#[test]
fn a_failed_move_rolls_back() {
    use std::os::unix::fs::PermissionsExt;
    let w = ready("failed-move");
    add(&w.q, "one", "One thing.");
    assert!(call(&w.q, &["park", "tools", "One thing.", "a question"]).is_ok());
    let parked = w.q.root.join("parked/tools");
    fs::set_permissions(&parked, fs::Permissions::from_mode(0o555)).unwrap(); // the old file cannot be removed
    let why = call(&w.q, &["later", "tools", "One thing.", "idea"]);
    fs::set_permissions(&parked, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(why.is_err());
    assert!(parked.join("one.json").exists());
    assert!(!w.q.root.join("later/tools/one.json").exists());
    assert_eq!(log(&w.q).lines().filter(|l| l.contains("not queued: queue move:")).count(), 1, "{}", log(&w.q));
}

#[test]
fn an_old_item_file_is_refused() {
    let w = ready("old-item");
    fs::create_dir_all(w.q.root.join("tools")).unwrap();
    fs::write(w.q.root.join("tools/old.item"), "**Old one.** *(S · bug)* Words.\n").unwrap();
    for how in [["done", "tools", "Old one.", "abc1234"], ["park", "tools", "Old one.", "why"], ["drop", "tools", "Old one.", "why"]] {
        assert_eq!(call(&w.q, &how), Err("tools/old: not a pair yet (waits for the conversion)".to_string()), "{}", how[0]);
    }
    assert_eq!(files(&w.q, "tools"), vec!["old.item"]);
}

#[test]
fn two_clones_both_land_by_a_rebase() {
    let w = ready("two-clones");
    add(&w.q, "x", "X thing.");
    add(&w.q, "y", "Y thing.");
    let other = second(&w);
    assert!(other.ensure());
    let before = git(&w.origin, &["rev-parse", "main"]);
    assert!(call(&w.q, &["park", "tools", "X thing.", "why"]).is_ok());
    assert!(call(&other, &["park", "tools", "Y thing.", "why"]).is_ok()); // its branch is behind: the push loses, the rebase goes
    assert_eq!(on_origin(&w), vec!["items/x.md", "items/y.md", "parked/tools/x.json", "parked/tools/y.json"]);
    assert_eq!(git(&w.origin, &["rev-parse", "main"]), before);
}

#[test]
fn a_push_that_cannot_go_is_said_three_times() {
    let w = ready("push-fails");
    let nowhere = w.tmp.join("nowhere.git");
    git(&w.clone, &["remote", "set-url", "origin", nowhere.to_str().unwrap()]);
    put(&w.q, "queued", "tools", "lonely", "Lonely.", json!({}), false);
    assert!(!w.q.save("added: lonely"));
    assert_eq!(log(&w.q).matches("queue folder: pull failed").count(), 3);
    assert_eq!(git(&w.q.root, &["log", "-1", "--format=%s"]), "added: lonely");
}

#[test]
fn no_worktree_no_git_in_the_clone() {
    let w = world("no-worktree");
    fs::create_dir_all(w.q.root.join("tools")).unwrap(); // a plain folder where the worktree should be
    fs::write(w.clone.join("dirty.txt"), "not for the queue").unwrap();
    git(&w.clone, &["add", "dirty.txt"]);
    let before = git(&w.clone, &["rev-parse", "main"]);
    assert!(!w.q.save("x"));
    assert_eq!(git(&w.clone, &["rev-parse", "main"]), before); // nothing committed on main
}

#[test]
fn a_hung_git_ends_and_the_lock_is_free() {
    let mut w = ready("hung-git");
    let bin = w.q.tools.join("fakebin"); // a git that never answers a push
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join("git"), "#!/bin/bash\ncase \" $* \" in *\" push \"*) exec sleep 30;; esac\nexec /usr/bin/git \"$@\"\n").unwrap();
    fs::set_permissions(bin.join("git"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    w.q.git_bin = bin.join("git");
    w.q.timeout = Duration::from_millis(500);
    let began = Instant::now();
    let ran = w.q.git(&["push", "origin", "queue"]);
    assert!(!ran.ok());
    assert!(began.elapsed() < Duration::from_secs(10));
    assert!(with_lock(&w.q.tools.join("state/queue-folder.lock.d"), || ()).is_ok());
    assert_eq!(log(&w.q).lines().filter(|l| l.contains("queue git timed out: push origin queue")).count(), 1);
}

#[test]
fn an_unknown_item_lets_the_lock_go() {
    let w = ready("unknown-item");
    add(&w.q, "same", "Same.");
    let why = call(&w.q, &["done", "tools", "Not there", "abc1234"]).unwrap_err();
    assert!(why.contains("no tools item 'Not there'"), "{why}");
    assert!(!w.q.tools.join("state/queue-folder.lock.d").exists()); // never held 2 min
}

#[test]
fn the_plan_file_goes_when_parked_or_done() {
    let w = ready("plan-goes");
    for (id, title) in [("one", "One thing."), ("two", "Two things."), ("three", "Three things.")] {
        add(&w.q, id, title);
    }
    let plans = w.q.tools.join("state/plans");
    fs::create_dir_all(&plans).unwrap();
    for name in ["tools-one-thing", "tools-two-things", "tools-three-things", "tools-no-such-item"] {
        fs::write(plans.join(format!("{name}.md")), "plan").unwrap();
    }
    assert!(call(&w.q, &["done", "tools", "One thing.", "abc1234"]).is_ok());
    assert!(call(&w.q, &["park", "tools", "Two things.", "why"]).is_ok());
    let mut left: Vec<String> = fs::read_dir(&plans).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    left.sort();
    assert_eq!(left, vec!["tools-no-such-item.md", "tools-three-things.md"]);
}

#[test]
fn a_move_onto_a_record_or_with_a_broken_why_is_refused() {
    let w = ready("move-refused");
    add(&w.q, "one", "One thing.");
    let before = git(&w.origin, &["rev-parse", "queue"]);
    assert!(call(&w.q, &["park", "tools", "One thing.", "two\nlines"]).is_err());
    assert_eq!(files(&w.q, "tools"), vec!["one.json"]);
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), before);
    put(&w.q, "done", "tools", "one", "One thing.", json!({"done": {"sha": "abc1234"}}), true); // its record is in done/ already
    let why = call(&w.q, &["done", "tools", "One thing.", "def5678"]).unwrap_err();
    assert!(why.contains("already there"), "{why}");
    assert_eq!(json_of(&w.q, "done/tools/one.json")["done"], json!({"sha": "abc1234"}));
}

#[test]
fn a_why_that_says_replaced_is_told_as_node_told_it() {
    for why in ["not fixed", "never shipped", "cut: not shipped, not fixed", "board polish, not delivery", "dropped", "moot: no release check", "duplicate of \"Other\""] {
        assert!(!is_replaced(why), "{why}");
    }
    for why in ["fixed in abc1234", "unparked by you", "passes on main abcdef0: done, no session", "shipped in abc1234", "fixed by 45a7ff42f",
        "built as fold-indent", "in abc1234", "folded into \"X\"", "merged into \"Y\""] {
        assert!(is_replaced(why), "{why}");
    }
}
