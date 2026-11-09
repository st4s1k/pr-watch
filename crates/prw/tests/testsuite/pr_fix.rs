//! What prw does to a PR, part 2 end to end: Auto-fix and the fix session's words. `prw` runs as a program with real
//! git on a temp bare remote, the fake gh and the fake claude. One scenario: findings and teammates' comments on a PR
//! with Auto-fix on start one fix session after 10 minutes (a claim holds it back), the session's words move its
//! items and end its job, the replies it drafts are posted after the push (or by the card's Post, once), the card's
//! presses reach your session, and a comment after the merge reaches it marked as merged.
use crate::common;

use common::ghworld::{answer, before_a_push, node, thread_quiet, world_for};
use common::gitworld::{git, kept, remote, Remote, BRANCH, TITLE};
use common::server::Server;
use common::{tag_env, wait, World};
use serde_json::{json, Value};
use testkit::Run;

pub(crate) const T0: &str = "2026-11-02T10:00:00Z";
pub(crate) const T9: &str = "2026-11-02T10:09:00Z";
pub(crate) const T10: &str = "2026-11-02T10:10:00Z";
const T20: &str = "2026-11-02T10:20:00Z";
pub(crate) const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
/// Private review is off: the push of this world's fixes does not wait for a review to read them.
const NO_REVIEW: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"mine": {"on": false}, "models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
pub(crate) const FIX: &str = "ORD-5-orders-167-fix";

fn thread(id: &str, by: &str, line: u32, body: &str) -> Value {
    json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": line,
        "comments": {"nodes": [{"author": {"login": by, "name": by.to_uppercase()}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
}

/// GitHub's world: PR 167 with a finding of yours and two comments of teammates, as `extra` changes it.
pub(crate) fn github(w: &World, remote: &Remote, extra: Value) {
    let mut fields = json!({"headRefOid": remote.head, "headRefName": BRANCH, "reviewThreads": {"nodes": [
        thread("PRRT_me", "me", 1, "rename it"), thread("t-1", "ann", 1, "why?"), thread("t-2", "bob", 2, "and this?")]}});
    for (name, value) in extra.as_object().expect("extra") {
        fields[name] = value.clone();
    }
    let open = if fields["merged"] == true {
        ""
    } else {
        "167\n"
    };
    let mut answers = before_a_push(&[167]);
    answers.extend([
        thread_quiet(),
        answer(
            &["api", "graphql"],
            &["addPullRequestReviewThreadReply"],
            "{}".into(),
        ),
        answer(
            &["api", "repos/acme/orders/pulls?state=open&per_page=100"],
            &[],
            open.into(),
        ),
        answer(
            &["api", "graphql"],
            &["name=orders"],
            world_for(&[(167, node(167, "me", TITLE, fields))]).to_string(),
        ),
    ]);
    w.s.world(&json!({ "answers": answers }).to_string());
}

/// `prw <words>` at `now`, with the session files of the tag `fix` on.
pub(crate) fn prw(w: &World, now: &str, words: &[&str]) -> Run {
    *w.now.borrow_mut() = now.into();
    let (args, log) = (w.log("fix-args"), w.log("fix"));
    w.run(&tag_env(&args, &log), "", words)
}

fn one_line(run: &Run) {
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(run.out.lines().count(), 1, "{}", run.out);
}

fn refused(run: &Run) {
    assert_eq!(
        (run.code, run.err.lines().count()),
        (1, 1),
        "{} {}",
        run.out,
        run.err
    );
}

fn items(w: &World) -> Vec<(String, String)> {
    let list = w.s.prw(&["state", "items", "orders#167", "--json"]).json();
    list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["item"].as_str().unwrap().into(),
                i["state"].as_str().unwrap().into(),
            )
        })
        .collect()
}

fn state_of(w: &World, item: &str) -> String {
    items(w)
        .into_iter()
        .find(|(id, _)| id == item)
        .unwrap_or_else(|| panic!("no item {item}"))
        .1
}

fn posts(w: &World) -> Vec<String> {
    w.s.gh_calls()
        .iter()
        .map(|call| call.join(" "))
        .filter(|call| call.contains("addPullRequestReviewThreadReply"))
        .collect()
}

fn session_log(w: &World, tag: &str) -> String {
    std::fs::read_to_string(w.log(tag)).unwrap_or_default()
}

fn checkout(w: &World) -> String {
    w.s.state()
        .join("checkouts")
        .join("orders-167")
        .display()
        .to_string()
}

#[test]
fn what_prw_does_to_a_pr_part_two() {
    let w = World::new(NO_REVIEW);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let check = |now| {
        let run = prw(&w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };

    // findings and comments make Fixing; the fix session waits 10 minutes, and a claim holds it back
    check(T0);
    let at = kept(&w.s, "orders#167");
    assert_eq!(at["state"], "fixing");
    let job = at["job"].as_str().unwrap().to_string();
    one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
    for id in ["f1", "f2", "f3"] {
        let run = prw(
            &w,
            T0,
            &[
                "state",
                "item",
                "orders#167",
                id,
                "found",
                "--by",
                "app",
                "--job",
                &job,
                "--kind",
                "finding",
            ],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }
    check(T9);
    assert!(w.sessions().is_empty(), "9 minutes is not 10");
    one_line(&prw(&w, T9, &["switch", "orders#167", "auto_fix", "off"]));
    check(T10);
    assert!(w.sessions().is_empty(), "Auto-fix is off for this PR");
    one_line(&prw(&w, T9, &["switch", "orders#167", "auto_fix", "on"]));
    one_line(&prw(&w, T9, &["claim", "orders", "167"]));
    check(T10);
    assert!(w.sessions().is_empty(), "a session claimed the PR");
    one_line(&prw(&w, T10, &["unclaim", "orders", "167"]));
    check(T10);
    let session = w.session(FIX).expect("one fix session");
    assert_eq!(session["pr"], "orders#167");
    let prompt = w.launched("fix");
    let prompt = prompt["args"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()
        .to_string();
    for told in ["f1", "f2", "t-1", "why?", "t-2", "and this?", &checkout(&w)] {
        assert!(prompt.contains(told), "{told}: {prompt}");
    }
    check(T20);
    assert_eq!(w.sessions().len(), 1, "one fix session, not one per check");

    // its words: open lists, ack reads, reply and comment answer, change and change-done, not-mine closes
    let open = prw(&w, T20, &["open", "orders", "167"]);
    assert_eq!(open.code, 0, "{}", open.err);
    for told in ["f1", "f2", "t-1", "t-2"] {
        assert!(open.out.contains(told), "{}", open.out);
    }
    one_line(&prw(&w, T20, &["ack", "orders", "167", "f1"]));
    let folder = checkout(&w);
    let stage = |name: &str| {
        std::fs::write(std::path::Path::new(&folder).join(name), "the fix\n").unwrap();
        git(&w.s, std::path::Path::new(&folder), &["add", name]);
    };
    one_line(&prw(
        &w,
        T20,
        &["reply", "orders", "167", "f1", "Is it needed?"],
    ));
    assert_eq!(state_of(&w, "f1"), "debating");
    refused(&prw(
        &w,
        T20,
        &[
            "reply", "orders", "167", "f1", "Fixed.", "--folder", "/nowhere",
        ],
    ));
    let nothing = prw(
        &w,
        T20,
        &[
            "reply", "orders", "167", "f1", "Fixed.", "--folder", &folder,
        ],
    );
    refused(&nothing);
    assert!(nothing.err.contains("nothing is staged"), "{}", nothing.err);
    assert_eq!(state_of(&w, "f1"), "debating", "the mark was refused");
    stage("fix.txt");
    one_line(&prw(
        &w,
        T20,
        &[
            "reply",
            "orders",
            "167",
            "f1",
            "Fixed: renamed.",
            "--folder",
            &folder,
        ],
    ));
    assert_eq!(state_of(&w, "f1"), "fixed_locally");
    one_line(&prw(
        &w,
        T20,
        &["not-mine", "orders", "167", "another ticket's", "f2"],
    ));
    assert_eq!(state_of(&w, "f2"), "not_relevant");
    refused(&prw(
        &w,
        T20,
        &["comment", "orders", "167", "t-1", "fixed", "renamed"],
    ));
    refused(&prw(
        &w,
        T20,
        &[
            "comment", "orders", "167", "t-1", "sorted", "x", "--folder", &folder,
        ],
    ));
    one_line(&prw(
        &w,
        T20,
        &[
            "comment",
            "orders",
            "167",
            "t-1",
            "fixed",
            "renamed",
            "--reply",
            "Fixed: renamed it.",
            "--folder",
            &folder,
        ],
    ));
    one_line(&prw(
        &w,
        T20,
        &[
            "comment",
            "orders",
            "167",
            "t-2",
            "not changed",
            "outside the ticket",
            "--reply",
            "Not in this PR.",
        ],
    ));
    one_line(&prw(
        &w,
        T20,
        &["change", "orders", "167", "use the new name"],
    ));
    assert_eq!(state_of(&w, "h1"), "open");
    // --finding names an open finding, else refused with the old words; it says the change is that finding's fix
    for (finding, said) in [
        ("f9", "no open finding f9; its open findings: f1, f3"),
        ("f2", "no open finding f2; its open findings: f1, f3"),
    ] {
        let run = prw(
            &w,
            T20,
            &["change", "orders", "167", "x", "--finding", finding],
        );
        refused(&run);
        assert!(
            run.err.contains(&format!("orders #167: {said}")),
            "{}",
            run.err
        );
    }
    assert!(
        !items(&w).iter().any(|(id, _)| id == "h2"),
        "refused: no change kept"
    );
    let before = state_of(&w, "f3");
    let handed = prw(
        &w,
        T20,
        &[
            "change",
            "orders",
            "167",
            "rename it too",
            "--why",
            "a link",
            "--finding",
            "f3",
        ],
    );
    one_line(&handed);
    assert!(
        handed.out.contains("h2") && handed.out.contains("with f3"),
        "{}",
        handed.out
    );
    assert_eq!(state_of(&w, "h2"), "open");
    assert!(
        wait(|| session_log(&w, "fix").contains("(a link)")),
        "--why reaches the session: {}",
        session_log(&w, "fix")
    );
    assert_eq!(
        state_of(&w, "f3"),
        before,
        "the finding waits for its change"
    );
    one_line(&prw(
        &w,
        T20,
        &[
            "change-done",
            "orders",
            "167",
            "h2",
            "renamed it too",
            "--folder",
            &folder,
        ],
    ));
    assert_eq!(state_of(&w, "h2"), "fixed_locally");
    assert_eq!(
        state_of(&w, "f3"),
        "fixed_locally",
        "the finding is done when its change is"
    );
    refused(&prw(
        &w,
        T20,
        &[
            "change-done",
            "orders",
            "167",
            "h9",
            "x",
            "--folder",
            &folder,
        ],
    ));
    one_line(&prw(
        &w,
        T20,
        &[
            "change-done",
            "orders",
            "167",
            "h1",
            "renamed",
            "--folder",
            &folder,
        ],
    ));
    assert_eq!(state_of(&w, "h1"), "fixed_locally");
    one_line(&prw(
        &w,
        T20,
        &["change", "orders", "167", "redraft the reply"],
    ));
    refused(&prw(
        &w,
        T20,
        &["change-done", "orders", "167", "h3", "redrafted"],
    ));
    assert_eq!(
        state_of(&w, "h3"),
        "open",
        "nothing staged, no --no-code: refused"
    );
    one_line(&prw(
        &w,
        T20,
        &[
            "change-done",
            "orders",
            "167",
            "h3",
            "redrafted",
            "--no-code",
        ],
    ));
    assert_eq!(
        state_of(&w, "h3"),
        "done",
        "a change closed with --no-code has nothing to push"
    );
    let now = w.run(
        &[("PR_WATCH_BACKGROUND", FIX)],
        "",
        &[
            "now",
            "orders",
            "167",
            "waiting for CI",
            "--waits",
            "CI",
            "--on",
            "GitHub",
        ],
    );
    one_line(&now);
    let line = w.session(FIX).unwrap();
    assert_eq!(
        (&line["doing"], &line["waits"], &line["on"]),
        (&json!("waiting for CI"), &json!("CI"), &json!("GitHub"))
    );
    one_line(&prw(
        &w,
        T20,
        &["net-failed", "orders", "167", "replies", "timeout"],
    ));
    one_line(&prw(&w, T20, &["post-replies", "orders", "167"]));
    assert!(posts(&w).is_empty(), "nothing is posted before the push");

    // a word outside the fix table is refused by the guard; the words of the table pass
    let limits = json!({"kind": "fix", "folders": [folder], "jira_keys": []}).to_string();
    let hook = |command: &str| {
        let call = json!({"tool_name": "Bash", "tool_input": {"command": command}, "cwd": folder});
        w.s.prw_with(&[], &call.to_string(), &["guard", &limits])
    };
    for word in [
        "change orders 167 x",
        "change orders 167 x --finding f1",
        "change-done orders 167 h1 x",
        "claim orders 167",
        "now orders 167 x",
    ] {
        assert_eq!(hook(&format!("prw {word}")).code, 0, "{word}");
    }
    assert_eq!(hook("prw merge orders 167").code, 2);

    // the card's Post posts a draft once; the push then posts the rest, and not that one twice
    let server = Server::start(&w.s, &[("PRW_NOW", T20)]);
    // the card lists the handed changes: h2 keeps its why (a link), its finding and who handed it; h1 has no why
    let status = server.api("GET", "/api/status", &json!({})).json();
    let handed = status["myPrs"][0]["handed"].as_array().unwrap().clone();
    let row = |id: &str| {
        handed
            .iter()
            .find(|h| h["id"] == id)
            .cloned()
            .unwrap_or(Value::Null)
    };
    assert_eq!(
        (&row("h2")["what"], &row("h2")["why"], &row("h2")["finding"]),
        (&json!("rename it too"), &json!("a link"), &json!("f3")),
        "{handed:?}"
    );
    assert!(
        row("h2")["by"].as_str().is_some_and(|by| !by.is_empty()),
        "{handed:?}"
    );
    assert_eq!(row("h1")["why"], "", "{handed:?}");
    let post = server.api(
        "POST",
        "/api/teamcomments/post",
        &json!({"repo": "orders", "pr": 167, "id": "t-2"}),
    );
    assert_eq!(
        (post.code, post.json()["ok"].clone()),
        (200, json!(true)),
        "{}",
        post.body
    );
    let twice = server.api(
        "POST",
        "/api/teamcomments/post",
        &json!({"repo": "orders", "pr": 167, "id": "t-2"}),
    );
    assert_eq!(twice.json()["ok"], false, "the draft is taken once");
    let mark = server.api(
        "POST",
        "/api/teamcomments/mark",
        &json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": "later"}),
    );
    assert_eq!(mark.json()["ok"], true, "{}", mark.body);
    assert_eq!(posts(&w).len(), 1);
    one_line(&prw(&w, T20, &["switch", "orders#167", "auto_push", "on"]));
    stage("fix.txt");
    let pushed = prw(&w, T20, &["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(pushed.code, 0, "{}", pushed.err);
    assert_eq!(pushed.json()["outcome"], "pushed");
    assert_eq!(remote.over_main(&w.s), (1, TITLE.to_string()));
    let posted = posts(&w);
    assert_eq!(posted.len(), 2, "{posted:?}");
    assert!(
        posted[0].contains("t-2") && posted[1].contains("t-1"),
        "{posted:?}"
    );
    assert_eq!(state_of(&w, "f1"), "pushed");
    assert_eq!(state_of(&w, "h3"), "done", "the push leaves it done");
    assert_eq!(kept(&w.s, "orders#167")["state"], "in_review");

    // the card's presses: Send reaches the fix session that holds the PR (never the ticket's), Auto-fix is the PR's switch
    let plan = w.start(
        "plan5",
        "plan",
        &["--repo", "orders", "--ticket", "ORD-5", "--folder", &folder],
    );
    assert_eq!(plan["result"], "started");
    let before = session_log(&w, "fix").len();
    let sent = server.api(
        "POST",
        "/api/action",
        &json!({"action": "thread-send", "repo": "orders", "pr": 167}),
    );
    assert_eq!(sent.json()["ok"], true, "{}", sent.body);
    assert!(
        wait(|| session_log(&w, "fix")[before..].contains("t-1")),
        "{}",
        session_log(&w, "fix")
    );
    assert!(
        !session_log(&w, "plan5").contains("t-1"),
        "{}",
        session_log(&w, "plan5")
    );
    let nobody = server.api(
        "POST",
        "/api/action",
        &json!({"action": "thread-send", "repo": "orders", "pr": 999}),
    );
    assert_eq!(nobody.json()["ok"], false);
    let off = server.api(
        "POST",
        "/api/action",
        &json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": false}),
    );
    assert_eq!(off.json()["ok"], true, "{}", off.body);
    let card = |server: &Server| {
        let status = server.api("GET", "/api/status", &json!({})).json();
        status["myPrs"][0]["autoFix"]["on"].clone()
    };
    assert_eq!(card(&server), false, "the card shows its switch");
    let on = server.api(
        "POST",
        "/api/action",
        &json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": true}),
    );
    assert_eq!(on.json()["ok"], true, "{}", on.body);
    assert_eq!(card(&server), true);
    let unknown = server.api(
        "POST",
        "/api/action",
        &json!({"action": "thread-tell", "repo": "orders", "pr": 167, "do": "sideways"}),
    );
    assert_eq!(unknown.json()["ok"], false);
    server.stop();

    // a comment after the merge, the session that holds the PR is told, marked as merged, once; the ticket's session never
    github(
        &w,
        &remote,
        json!({"merged": true, "reviewThreads": {"nodes": [thread("t-3", "carl", 3, "too late?")]}}),
    );
    check(T20);
    assert_eq!(kept(&w.s, "orders#167")["state"], "merged");
    assert!(
        wait(|| session_log(&w, "fix").contains("too late?")),
        "{}",
        session_log(&w, "fix")
    );
    let told = session_log(&w, "fix");
    let line = told
        .lines()
        .find(|line| line.contains("too late?"))
        .unwrap();
    assert!(
        line.contains("merged") && line.contains("orders#167"),
        "{line}"
    );
    check(T20);
    assert_eq!(session_log(&w, "fix").matches("too late?").count(), 1);
    assert!(!session_log(&w, "plan5").contains("too late?"));
}

const REBASING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_rebase": {"on": true},
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;

/// A PR in Fixing that is behind main is rebased once its fix session has ended, never under one that runs.
#[test]
fn a_pr_in_fixing_is_rebased_once_its_fix_session_has_ended() {
    let w = World::new(REBASING);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let check = |now| {
        let run = prw(&w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    check(T0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
    check(T10);
    let session = w.session(FIX).expect("one fix session");

    // main moves while the session runs: the PR is behind, and nothing is rebased under the session
    remote.main_moves(&w.s, "c.txt", "from main\n");
    github(
        &w,
        &remote,
        json!({"baseRefName": "main", "mergeable": "MERGEABLE", "mergeStateStatus": "BEHIND"}),
    );
    check(T20);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    assert_eq!(remote.branch_head(&w.s), remote.head);

    // the session ends: the next check rebases the PR, one commit over the new main
    let quit = w.s.prw(&["send", session["id"].as_str().unwrap(), "quit"]);
    assert_eq!(quit.code, 0, "{}", quit.err);
    assert!(wait(|| w.session(FIX).is_none()), "the session ended");
    check(T20);
    assert_ne!(remote.branch_head(&w.s), remote.head);
    assert_eq!(remote.commits_over(&w.s, "main", BRANCH), 1);
    assert_eq!(remote.file(&w.s, "c.txt"), "from main");
}

/// A PR in Fixing with no item open and nothing staged ends its fix job as "nothing to fix" once its fix session is
/// idle or gone, never under one that works.
#[test]
fn a_pr_in_fixing_with_nothing_open_is_freed_once_its_fix_session_is_idle_or_gone() {
    for ends in ["idle", "quit"] {
        let w = World::new(CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        let check = |now| {
            let run = prw(&w, now, &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        check(T0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
        check(T10);
        let session = w.session(FIX).expect("one fix session");
        let id = session["id"].as_str().unwrap();

        // the comments are answered on GitHub, nothing is open: the session still works, the PR stays in Fixing
        github(&w, &remote, json!({"reviewThreads": {"nodes": []}}));
        check(T20);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing", "{ends}");

        // the session goes idle or quits: the job ends and the PR leaves Fixing
        let run = if ends == "idle" {
            w.s.prw(&["event", id, "idle"])
        } else {
            w.s.prw(&["send", id, "quit"])
        };
        assert_eq!(run.code, 0, "{}", run.err);
        if ends == "quit" {
            assert!(wait(|| w.session(FIX).is_none()), "the session ended");
        }
        check(T20);
        assert_ne!(kept(&w.s, "orders#167")["state"], "fixing", "{ends}");
    }
}

/// With Auto-fix off (global on, the PR's own switch never set), a PR of yours in Fixing whose findings are all
/// answered leaves Fixing at the next check, and no fix session starts.
#[test]
fn a_pr_of_yours_in_fixing_with_auto_fix_off_leaves_fixing_once_nothing_is_open() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let check = |now| {
        let run = prw(&w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    check(T0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");

    github(&w, &remote, json!({"reviewThreads": {"nodes": []}}));
    check(T20);
    assert_ne!(kept(&w.s, "orders#167")["state"], "fixing");
    assert!(w.session(FIX).is_none(), "Auto-fix is off: no fix session");
    let log =
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default();
    assert!(log.contains("nothing to fix"), "{log}");
}

/// A skip because Auto-fix is off leaves one line in actions.log, not one at each check.
#[test]
fn fixing_with_auto_fix_off_logs_its_skip_once() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    for now in [T0, T20, "2026-11-02T10:30:00Z"] {
        let run = prw(&w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    assert!(w.session(FIX).is_none(), "Auto-fix is off: no fix session");
    let log =
        std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default();
    assert_eq!(
        log.matches("Auto-fix is off for this PR").count(),
        1,
        "{log}"
    );
}

/// A PR of yours met for the first time has Auto-fix and Auto-push off: no fix session starts, however long it waits,
/// and its card shows both off. Turned on by hand, the fix session starts.
#[test]
fn a_pr_met_for_the_first_time_starts_with_auto_fix_and_auto_push_off() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let check = |now| {
        let run = prw(&w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    check(T0);
    assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
    check(T20);
    assert!(w.sessions().is_empty(), "Auto-fix is off for a new PR");
    let server = Server::start(&w.s, &[("PRW_NOW", T20)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(status["myPrs"][0]["autoFix"]["on"], false);
    assert_eq!(status["myPrs"][0]["fixPush"]["on"], false);
    drop(server);

    one_line(&prw(&w, T20, &["switch", "orders#167", "auto_fix", "on"]));
    check(T20);
    assert!(
        w.session(FIX).is_some(),
        "turned on by hand, the fix session starts"
    );
}

/// A change closed with `--no-code` goes Agreed then Done by the `edited` move, so the log never reads as a fix.
#[test]
fn a_change_closed_with_no_code_goes_agreed_then_done_never_fixed() {
    let w = World::new(NO_REVIEW);
    let remote = remote(&w.s);
    github(&w, &remote, json!({}));
    let check = |now| {
        let run = prw(&w, now, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    };
    check(T0);
    let job = kept(&w.s, "orders#167")["job"]
        .as_str()
        .unwrap()
        .to_string();
    one_line(&prw(&w, T0, &["switch", "orders#167", "auto_fix", "on"]));
    let found = prw(
        &w,
        T0,
        &[
            "state",
            "item",
            "orders#167",
            "f1",
            "found",
            "--by",
            "app",
            "--job",
            &job,
            "--kind",
            "finding",
        ],
    );
    assert_eq!(found.code, 0, "{}", found.err);
    check(T10);
    one_line(&prw(
        &w,
        T20,
        &[
            "change",
            "orders",
            "167",
            "redraft the reply",
            "--finding",
            "f1",
        ],
    ));
    one_line(&prw(
        &w,
        T20,
        &[
            "change-done",
            "orders",
            "167",
            "h1",
            "redrafted",
            "--no-code",
        ],
    ));
    assert_eq!(state_of(&w, "h1"), "done");
    assert_eq!(state_of(&w, "f1"), "done", "the rider is done with it");
    let log = std::fs::read_to_string(w.s.state().join("logs/state-machine.log")).unwrap();
    for id in ["h1", "f1"] {
        let moves: Vec<&str> = log
            .lines()
            .filter(|l| l.contains(&format!("/{id}:")))
            .collect();
        for word in ["(agree)", "(edited)"] {
            assert!(moves.iter().any(|l| l.contains(word)), "{id} {word}: {log}");
        }
        for word in ["(fixed)", "(applied)", "Fixed locally"] {
            assert!(
                !moves.iter().any(|l| l.contains(word)),
                "{id} {word}: {log}"
            );
        }
    }
    // other staged code is pushed without the change asking for anything
    let folder = checkout(&w);
    std::fs::write(std::path::Path::new(&folder).join("fix.txt"), "the fix\n").unwrap();
    git(&w.s, std::path::Path::new(&folder), &["add", "fix.txt"]);
    one_line(&prw(&w, T20, &["switch", "orders#167", "auto_push", "on"]));
    let staged = prw(&w, T20, &["fixes-staged", "orders", "167", "--json"]);
    assert_eq!(staged.code, 0, "{}", staged.err);
    assert_eq!(state_of(&w, "h1"), "done");
}
