//! A ticket's parts, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh, the fake claude and a
//! real git remote. The plan names a change in a second watched repo (`Also in:`): PR Watch's own session starts there,
//! once, beside the ticket's session, is told Build it when the ticket builds, opens its PR with `prw pr-staged
//! <KEY>@<repo>`, and ends once that PR is open; the plan's `Merges first:` holds the part's PR until the ticket's merges.
use crate::common;

use common::ghworld::{answer, node, open_prs_with, world_for};
use common::gitworld::git;
use common::ticketworld::{
    check, check_with, post, prompt, say, serve, setup_with_remote, stage, ticket,
};
use common::wait;
use serde_json::{json, Value};

const KEY: &str = "API-10";
const STORY: &str = "plan-API-10-orders";
const PART: &str = "build-API-10-ops";
const URL: &str = "https://github.com/acme/ops/pull/168";

fn creates(w: &common::World) -> Vec<Vec<String>> {
    w.s.gh_calls()
        .into_iter()
        .filter(|call| call.starts_with(&["pr".to_string(), "create".to_string()]))
        .collect()
}

fn parts(w: &common::World) -> Vec<Value> {
    w.sheet()
        .into_iter()
        .filter(|one| one["key"] == "API-10@ops")
        .collect()
}

#[test]
fn a_plans_other_repo_gets_a_session_that_builds_its_part_and_its_pr_merges_after_the_first() {
    let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
    // ops has the same remote as orders in this sandbox
    let config = w.s.home().join(".gitconfig");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(&format!(
        "[url \"{}\"]\n\tinsteadOf = https://github.com/acme/ops.git\n\tinsteadOf = git@github.com:acme/ops.git\n",
        remote.dir.display()
    ));
    std::fs::write(&config, text).unwrap();
    let server = serve(&w, "story");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, (STORY, "story"), &["step", KEY, word]).code, 0);
    }
    let work = w.s.state().join("tickets").join(KEY);
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        "Repo: orders\nAlso in: ops: the ops side of the void flag\nAlso in: nowhere: not watched\nMerges first: orders\n",
    )
    .unwrap();
    std::fs::write(work.join("notes-ops.md"), "Base: main, nothing else\n").unwrap();

    // the plan is ready: the part starts in ops, once, with its own folder and its change in the first prompt
    check_with(&w, "2026-11-02T09:05:00Z", "part");
    let mine = parts(&w);
    assert_eq!(mine.len(), 1, "{:?}", w.sheet());
    assert_eq!(mine[0]["id"], PART);
    assert_eq!(mine[0]["kind"], "build");
    assert!(
        mine[0]["folder"].as_str().unwrap().ends_with("ops-API-10"),
        "{}",
        mine[0]
    );
    let first = prompt(&w, "part", 0);
    assert!(first.contains("the ops side of the void flag"), "{first}");
    assert!(first.contains("API-10@ops"), "{first}");
    assert!(
        first.contains(work.to_str().unwrap()) || first.contains("$WORK"),
        "{first}"
    );
    assert!(
        w.session(STORY).is_some(),
        "the ticket's own session goes on"
    );
    check_with(&w, "2026-11-02T09:06:00Z", "part");
    assert_eq!(parts(&w).len(), 1, "a second check starts no second part");
    assert_eq!(w.launches("part", 1).len(), 1);

    // Build it on the ticket: the part is told at the next check, not before
    let log = |name: &str| std::fs::read_to_string(w.log(name)).unwrap_or_default();
    assert!(!log("part").contains("Build it"));
    let version = stage(&w, KEY)["version"].clone();
    let built = post(
        &server,
        "/api/tickets/build",
        &json!({"key": KEY, "version": version}),
    );
    assert_eq!(built["ok"], true, "{built}");
    check_with(&w, "2026-11-02T09:07:00Z", "part");
    assert!(wait(|| log("part").contains("Build it")), "{}", log("part"));

    // the part stages its change in ops and says its word: one branch, one commit, one PR, ready for review
    let folder = w.s.state().join("checkouts/tickets/ops-API-10");
    std::fs::write(folder.join("ops.txt"), "the ops side\n").unwrap();
    git(&w.s, &folder, &["add", "ops.txt"]);
    let (message, body) = (work.join("commit-ops.md"), work.join("description-ops.md"));
    std::fs::write(&message, "Add the ops side of the void flag\n").unwrap();
    std::fs::write(&body, "What: the ops side.\nWhy: API-10.\n").unwrap();
    w.s.world(
        &json!({"answers": [answer(&["pr", "create"], &[], format!("{URL}\n"))]}).to_string(),
    );
    let words = [
        "pr-staged",
        "API-10@ops",
        "--title",
        "Add the ops side",
        "--message-file",
        message.to_str().unwrap(),
        "--body-file",
        body.to_str().unwrap(),
    ];
    let opened = say(&w, (PART, "part"), &words);
    assert_eq!(opened.code, 0, "{}", opened.err);
    assert!(opened.out.contains(URL), "{}", opened.out);
    let made = creates(&w);
    assert_eq!(made.len(), 1, "{made:?}");
    let at = |flag: &str| {
        let place = made[0].iter().position(|arg| arg == flag).unwrap();
        made[0][place + 1].clone()
    };
    assert_eq!(
        (at("--repo"), at("--head"), at("--base"), at("--title")),
        (
            "acme/ops".into(),
            KEY.into(),
            "main".into(),
            "[API-10] Add the ops side".into()
        )
    );
    assert!(!made[0].iter().any(|arg| arg.contains("draft")), "{made:?}");
    assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);
    assert_eq!(remote.file_of(&w.s, KEY, "ops.txt"), "the ops side");

    // both PRs are known at the next check: the part's session ends, and the ops PR waits for the orders PR
    let (theirs, ours) = (
        node(167, "me", "API-10 The orders side", json!({})),
        node(168, "me", "[API-10] Add the ops side", json!({})),
    );
    let ops = vec![
        answer(
            &["api", "repos/acme/ops/pulls?state=open&per_page=100"],
            &[],
            "168\n".into(),
        ),
        answer(
            &["api", "graphql"],
            &["name=ops"],
            world_for(&[(168, ours)]).to_string(),
        ),
        answer(
            &["api", "graphql"],
            &["refPrefix"],
            json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        ),
    ];
    open_prs_with(&w.s, &[(167, theirs)], ops);
    check(&w, "2026-11-02T09:08:00Z");
    assert!(wait(|| w.state_of(PART) == "ended"), "{:?}", w.sheet());
    let again = say(&w, (PART, "part"), &words);
    assert_eq!(again.code, 0, "{}", again.err);
    assert!(again.out.contains("no second PR"), "{}", again.out);
    assert_eq!(creates(&w).len(), 1);
    // the merge line shows only while Merge is on
    let mut config: Value =
        serde_json::from_str(&std::fs::read_to_string(w.s.state().join("config.json")).unwrap())
            .unwrap();
    config["auto_merge"] = json!({"on": true});
    w.s.config(&config.to_string());
    let cards = w.run(&[], "", &["cards", "--json"]).json();
    let held = |key: &str| {
        cards["cards"]
            .as_array()
            .unwrap()
            .iter()
            .find(|card| card["key"] == key)
            .map(|card| card["merge"]["text"].clone())
            .unwrap_or_else(|| panic!("{key} is on My PRs: {cards}"))
    };
    assert_eq!(held("ops#168"), "held: waits for orders #167 to merge");
    assert_ne!(held("orders#167"), "held: waits for orders #167 to merge");
}

#[test]
fn a_part_ends_when_its_ticket_stops_and_starts_again_when_it_resumes() {
    let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
    let config = w.s.home().join(".gitconfig");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(&format!(
        "[url \"{}\"]\n\tinsteadOf = https://github.com/acme/ops.git\n",
        remote.dir.display()
    ));
    std::fs::write(&config, text).unwrap();
    let server = serve(&w, "story");
    assert_eq!(
        post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
        true
    );
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, (STORY, "story"), &["step", KEY, word]).code, 0);
    }
    let work = w.s.state().join("tickets").join(KEY);
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(
        work.join("plan.md"),
        "Repo: orders\nAlso in: ops: the ops side\n",
    )
    .unwrap();
    check_with(&w, "2026-11-02T09:05:00Z", "part");
    assert_eq!(parts(&w).len(), 1);
    assert!(wait(|| w.state_of(PART) == "working"), "{:?}", w.sheet());

    // Build it, then Stop on the ticket: its part ends at the next check
    let built = post(
        &server,
        "/api/tickets/build",
        &json!({"key": KEY, "version": stage(&w, KEY)["version"]}),
    );
    assert_eq!(built["ok"], true, "{built}");
    let stopped = post(
        &server,
        "/api/tickets/stop",
        &json!({"key": KEY, "version": stage(&w, KEY)["version"]}),
    );
    assert_eq!(stopped["ok"], true, "{stopped}");
    check_with(&w, "2026-11-02T09:06:00Z", "part");
    assert!(wait(|| w.state_of(PART) == "ended"), "{:?}", w.sheet());

    // Resume: the story's session goes on and the part's conversation is taken up again, under its own id
    let resumed = post(
        &server,
        "/api/tickets/resume",
        &json!({"key": KEY, "version": stage(&w, KEY)["version"]}),
    );
    assert_eq!(resumed["ok"], true, "{resumed}");
    for word in ["plan", "planned"] {
        assert_eq!(say(&w, (STORY, "story"), &["step", KEY, word]).code, 0);
    }
    check_with(&w, "2026-11-02T09:07:00Z", "part");
    assert!(wait(|| w.state_of(PART) == "working"), "{:?}", w.sheet());
    assert_eq!(parts(&w).len(), 1, "one record, taken up again");
}
