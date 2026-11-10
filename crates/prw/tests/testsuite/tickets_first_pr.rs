//! A ticket's first PR, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh, the fake claude
//! and a real git remote. The build session stages its change in the ticket's folder and says `prw pr-staged`: PR Watch
//! makes the branch named after the key from the plan's base, commits with the session's message file, pushes the
//! branch and opens the PR ready for review (never a draft). A second word opens no second PR, and My PRs shows the PR.
use crate::common;

use common::ghworld::{answer, node, open_prs_with};
use common::gitworld::git;
use common::ticketworld::{check, kept, post, say, serve, setup_with_remote, ticket};
use serde_json::{json, Value};

const KEY: &str = "API-10";
const ID: &str = "API-10-orders-plan";
const URL: &str = "https://github.com/acme/orders/pull/167";

fn creates(w: &common::World) -> Vec<Vec<String>> {
    w.s.gh_calls()
        .into_iter()
        .filter(|call| call.starts_with(&["pr".to_string(), "create".to_string()]))
        .collect()
}

#[test]
fn the_staged_word_opens_the_first_pr_from_the_plans_base_and_a_second_opens_none() {
    let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "first");
    let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
    assert_eq!(started["ok"], true, "{started}");
    // the start made the folder and the session: the server's own checks must not touch the folder or the store while
    // the test stages and says its words (a lock held under load failed the word)
    server.stop();
    let me = (ID, "first");
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, me, &["step", KEY, word]).code, 0, "{word}");
    }
    let built = w.run(
        &[],
        "",
        &["state", "move", "step", KEY, "build_it", "--by", "you"],
    );
    assert_eq!(built.code, 0, "{}", built.err);

    // the plan names the base; the session stages its change and writes its texts
    let work = w.s.state().join("tickets").join(KEY);
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        "# API-10\n\nRepo: orders\nBase: main, nothing it needs is only in an open PR\n",
    )
    .unwrap();
    let folder = w.s.state().join("checkouts/tickets/orders-API-10");
    std::fs::write(folder.join("void.txt"), "the void flag\n").unwrap();
    git(&w.s, &folder, &["add", "void.txt"]);
    let (message, body) = (work.join("commit.md"), work.join("description.md"));
    std::fs::write(
        &message,
        "Add the void flag to orders\n\nWhy: it was missing.\n",
    )
    .unwrap();
    std::fs::write(&body, "What: the void flag.\nWhy: API-10.\n").unwrap();
    let words = |title: &'static str| {
        [
            "pr-staged",
            KEY,
            "--title",
            title,
            "--message-file",
            message.to_str().unwrap(),
            "--body-file",
            body.to_str().unwrap(),
        ]
        .map(String::from)
    };
    let said = |title| {
        let owned = words(title);
        let args: Vec<&str> = owned.iter().map(String::as_str).collect();
        say(&w, me, &args)
    };

    // only after the tests: the step is Building, not Testing
    w.s.world(
        &json!({"answers": [answer(&["pr", "create"], &[], format!("{URL}\n"))]}).to_string(),
    );
    let early = said("Add the void flag");
    assert_eq!(early.code, 2, "{}", early.out);
    assert!(early.err.contains("step"), "{}", early.err);
    assert!(creates(&w).is_empty());
    assert_eq!(say(&w, me, &["step", KEY, "test"]).code, 0);

    // the word: one branch named after the key, one commit with the message file, one PR, ready for review
    let opened = said("Add the void flag");
    assert_eq!(opened.code, 0, "{}", opened.err);
    assert!(opened.out.contains(URL), "{}", opened.out);
    assert_eq!(kept(&w, KEY)["state"], "pr");
    assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);
    assert_eq!(remote.file_of(&w.s, KEY, "void.txt"), "the void flag");
    assert_eq!(
        git(&w.s, &remote.dir, &["log", "-1", "--format=%s", KEY]),
        "Add the void flag to orders"
    );
    let made = creates(&w);
    assert_eq!(made.len(), 1, "{made:?}");
    let at = |flag: &str| {
        let place = made[0].iter().position(|arg| arg == flag).unwrap();
        made[0][place + 1].clone()
    };
    assert_eq!(
        (at("--base"), at("--head"), at("--title")),
        (
            "main".into(),
            KEY.into(),
            "[API-10] Add the void flag".into()
        )
    );
    assert_eq!(at("--body-file"), body.to_str().unwrap());
    assert!(!made[0].iter().any(|arg| arg.contains("draft")), "{made:?}");
    // the ticket's folder lets go of the branch for the PR's own fix session
    assert_eq!(
        git(&w.s, &folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "HEAD"
    );

    // a second word opens no second PR and pushes nothing new, before the check has shown the PR as well
    w.s.world(
        &json!({"answers": [
            answer(&["pr", "list"], &[], format!("{URL}\n")),
            answer(&["pr", "create"], &[], format!("{URL}\n")),
        ]})
        .to_string(),
    );
    let again = said("Add the void flag");
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.contains("no second PR"), "{}", again.out);
    assert_eq!(creates(&w).len(), 1);
    assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);

    // My PRs shows it at the next check
    let pr: Value = node(
        167,
        "me",
        "[API-10] Add the void flag",
        json!({"headRefName": KEY}),
    );
    open_prs_with(&w.s, &[(167, pr)], vec![]);
    check(&w, "2026-11-02T09:05:00Z");
    let cards = w.run(&[], "", &["cards", "--json"]).json();
    assert!(
        cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .any(|card| card["key"] == "orders#167"),
        "{cards}"
    );
}

#[test]
fn a_word_with_nothing_staged_opens_no_pr() {
    let (w, _jira, _remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, "bare");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    // the server's own checks must not touch the folder or the store while the test says its words
    server.stop();
    let me = (ID, "bare");
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, me, &["step", KEY, word]).code, 0);
    }
    assert_eq!(
        w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "build_it", "--by", "you"]
        )
        .code,
        0
    );
    assert_eq!(say(&w, me, &["step", KEY, "test"]).code, 0);
    let text = w.s.home().join("text.md");
    std::fs::write(&text, "x\n").unwrap();
    let t = text.to_str().unwrap();
    w.s.world(
        &json!({"answers": [answer(&["pr", "create"], &[], format!("{URL}\n"))]}).to_string(),
    );
    let run = say(
        &w,
        me,
        &[
            "pr-staged",
            KEY,
            "--title",
            "Add it",
            "--message-file",
            t,
            "--body-file",
            t,
        ],
    );
    assert_eq!(run.code, 2, "{}", run.out);
    assert!(run.err.contains("nothing is staged"), "{}", run.err);
    assert!(creates(&w).is_empty());
    assert_eq!(kept(&w, KEY)["state"], "test");
}

/// A started ticket whose session said its steps up to test, with a change staged in its folder and the texts written.
fn at_test(name: &str) -> (common::World, (std::path::PathBuf, std::path::PathBuf)) {
    let (w, _remote, texts) = at_test_on(name, "main");
    (w, texts)
}

/// `at_test` with the plan naming `base`, and the remote.
fn at_test_on(
    name: &str,
    base: &str,
) -> (
    common::World,
    common::gitworld::Remote,
    (std::path::PathBuf, std::path::PathBuf),
) {
    let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, name);
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    server.stop();
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, (ID, name), &["step", KEY, word]).code, 0);
    }
    let built = w.run(
        &[],
        "",
        &["state", "move", "step", KEY, "build_it", "--by", "you"],
    );
    assert_eq!(built.code, 0, "{}", built.err);
    let work = w.s.state().join("tickets").join(KEY);
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        format!("# API-10\n\nRepo: orders\nBase: {base}\n"),
    )
    .unwrap();
    let folder = w.s.state().join("checkouts/tickets/orders-API-10");
    std::fs::write(folder.join("void.txt"), "the void flag\n").unwrap();
    git(&w.s, &folder, &["add", "void.txt"]);
    let (message, body) = (work.join("commit.md"), work.join("description.md"));
    std::fs::write(&message, "Add the void flag\n\nWhy: it was missing.\n").unwrap();
    std::fs::write(&body, "What: the void flag.\nWhy: API-10.\n").unwrap();
    (w, remote, (message, body))
}

#[test]
fn a_ticket_on_pr_with_no_pr_open_gets_its_pr_from_the_staged_word() {
    let (w, (message, body)) = at_test("lost");
    // the step word of 2026-11-09: said before any PR existed, it left the ticket on pr with nothing open
    let lost = w.run(
        &[],
        "",
        &["state", "move", "step", KEY, "test", "--by", "session:lost"],
    );
    assert_eq!(lost.code, 0, "{}", lost.err);
    let lost = w.run(
        &[],
        "",
        &[
            "state",
            "move",
            "step",
            KEY,
            "pr_opened",
            "--by",
            "session:lost",
        ],
    );
    assert_eq!(lost.code, 0, "{}", lost.err);
    w.s.world(
        &json!({"answers": [
            answer(&["pr", "list"], &[], String::new()),
            answer(&["pr", "create"], &[], format!("{URL}\n")),
        ]})
        .to_string(),
    );
    let opened = say(
        &w,
        (ID, "lost"),
        &[
            "pr-staged",
            KEY,
            "--title",
            "Add the void flag",
            "--message-file",
            message.to_str().unwrap(),
            "--body-file",
            body.to_str().unwrap(),
        ],
    );
    assert_eq!(opened.code, 0, "{}", opened.err);
    assert!(opened.out.contains(URL), "{}", opened.out);
    assert_eq!(creates(&w).len(), 1);
    assert_eq!(kept(&w, KEY)["state"], "pr");
}

#[test]
fn the_step_word_pr_is_refused_while_no_pr_is_open() {
    let (w, _texts) = at_test("early");
    assert_eq!(say(&w, (ID, "early"), &["step", KEY, "test"]).code, 0);
    let early = say(&w, (ID, "early"), &["step", KEY, "pr"]);
    assert_ne!(early.code, 0, "{}", early.out);
    assert!(
        early
            .err
            .contains("API-10: no PR is open; `prw pr-staged` opens it and moves the step"),
        "{}",
        early.err
    );
    assert_eq!(kept(&w, KEY)["state"], "test");
}

fn folder_of(w: &common::World) -> std::path::PathBuf {
    w.s.state().join("checkouts/tickets/orders-API-10")
}

/// A started ticket at Plan ready whose plan names `base`; `before` changes the folder, then Build it is clicked.
/// The click's answer and the remote.
fn built_on(
    name: &str,
    base: &str,
    before: impl FnOnce(&std::path::Path),
) -> (common::World, common::gitworld::Remote, Value) {
    let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
    let server = serve(&w, name);
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, (ID, name), &["step", KEY, word]).code, 0);
    }
    let work = w.s.state().join("tickets").join(KEY);
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        format!("# API-10\n\nRepo: orders\nBase: {base}\n"),
    )
    .unwrap();
    before(&folder_of(&w));
    let version = common::ticketworld::stage(&w, KEY)["version"].clone();
    let built = post(
        &server,
        "/api/tickets/build",
        &json!({"key": KEY, "version": version}),
    );
    server.stop();
    (w, remote, built)
}

fn head_of_folder(w: &common::World) -> String {
    git(&w.s, &folder_of(w), &["rev-parse", "HEAD"])
}

#[test]
fn build_it_puts_the_folder_on_the_plans_base() {
    let branch = common::gitworld::BRANCH;
    let (w, remote, built) = built_on("onbase", branch, |folder| {
        std::fs::write(folder.join("mine.txt"), "untracked\n").unwrap();
    });
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(head_of_folder(&w), remote.head_of(&w.s, branch));
    assert_ne!(head_of_folder(&w), remote.head_of(&w.s, "main"));
    let folder = folder_of(&w);
    assert_eq!(
        git(&w.s, &folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "HEAD"
    );
    assert!(folder.join("mine.txt").exists(), "untracked files stay");
}

#[test]
fn build_it_with_base_main_leaves_the_folder_on_main() {
    let (w, remote, built) = built_on("onmain", "main", |_| {});
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
}

#[test]
fn build_it_leaves_a_folder_with_a_tracked_change_alone() {
    let (w, remote, built) = built_on("dirty", common::gitworld::BRANCH, |folder| {
        std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
    });
    assert_eq!(built["ok"], true, "{built}");
    assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
    assert_eq!(
        std::fs::read_to_string(folder_of(&w).join("a.txt")).unwrap(),
        "changed\n"
    );
}

#[test]
fn the_staged_word_branches_from_a_base_other_than_main_and_opens_the_pr_against_it() {
    let base = common::gitworld::BRANCH;
    let (w, remote, (message, body)) = at_test_on("stacked", base);
    assert_eq!(say(&w, (ID, "stacked"), &["step", KEY, "test"]).code, 0);
    w.s.world(
        &json!({"answers": [
            answer(&["pr", "list"], &[], String::new()),
            answer(&["pr", "create"], &[], format!("{URL}\n")),
        ]})
        .to_string(),
    );
    // the folder's head is main, the change is staged, the plan names the other base
    assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
    let opened = say(
        &w,
        (ID, "stacked"),
        &[
            "pr-staged",
            KEY,
            "--title",
            "Add the void flag",
            "--message-file",
            message.to_str().unwrap(),
            "--body-file",
            body.to_str().unwrap(),
        ],
    );
    assert_eq!(opened.code, 0, "{}", opened.err);
    assert_eq!(remote.commits_over(&w.s, base, KEY), 1);
    assert_eq!(remote.file_of(&w.s, KEY, "b.txt"), "the thing");
    assert_eq!(remote.file_of(&w.s, KEY, "void.txt"), "the void flag");
    let made = creates(&w);
    assert_eq!(made.len(), 1, "{made:?}");
    let place = made[0].iter().position(|arg| arg == "--base").unwrap();
    assert_eq!(made[0][place + 1], base);
}
