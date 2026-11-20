use super::*;
use crate::fake::{Fake, CWD, TICKETS};

const AWAY: &str = "/work/acme-architecture";
const STORY: &str = "/fixture/tickets/acme-invoices/ABC-100";

fn locate(fake: &Fake, cwd: &str, key: &str) -> Result<Story, NotFound> {
    Story::locate(fake, Path::new(cwd), key, Path::new(TICKETS))
}

fn story_key(fake: &Fake, key: &str) -> Option<String> {
    locate(fake, CWD, key).ok().map(|story| story.story_key)
}

fn why(fake: &Fake, key: &str) -> String {
    locate(fake, AWAY, key)
        .err()
        .map(|not| not.why)
        .unwrap_or_default()
}

fn probe(fake: &Fake, cwd: &str) -> Value {
    Probe::of(fake, Path::new(cwd), Path::new(TICKETS)).to_json()
}

#[test]
fn probe_says_the_service_the_story_and_away() {
    let fake = Fake::new();
    assert_eq!(
        probe(&fake, CWD),
        json!({"service": "acme-invoices", "key": "ABC-102", "branch": "feature/ABC-102", "away": false})
    );
    assert_eq!(
        probe(&fake, "/work/tools"),
        json!({"service": "tools", "key": null, "away": true})
    );
    let mut outside = fake.clone();
    outside.outside_git = true;
    assert_eq!(
        probe(&outside, "/tmp"),
        json!({"service": null, "key": null, "away": false})
    );
}

#[test]
fn a_key_finds_its_story_and_main_takes_the_newest_branch_with_one() {
    let fake = Fake::new();
    assert_eq!(story_key(&fake, "ABC-103").as_deref(), Some("ABC-100")); // a subtask's key: its story
    assert_eq!(story_key(&fake, "ABC-100").as_deref(), Some("ABC-100"));
    assert_eq!(story_key(&fake, "ABC-999"), None);
    let main = fake.with(json!({"head": "main"}), json!({}));
    assert_eq!(story_key(&main, "").as_deref(), Some("ABC-100"));
}

#[test]
fn a_pick_holds_whatever_branch_the_folder_is_on() {
    // two sessions share one folder: the other one's checkout must not undo this one's pick
    for head in ["feature/ABC-102", "feature/ABC-111", "main"] {
        let fake = Fake::new().with(json!({"head": head}), json!({}));
        let story = locate(&fake, CWD, "ABC-110")
            .ok()
            .expect("ABC-110 has a story folder");
        assert_eq!((story.story_key.as_str(), story.pinned), ("ABC-110", true));
    }
}

#[test]
fn nested_folders_are_found() {
    let fake = Fake::new();
    let mut moved = serde_json::Map::new();
    for path in fake.files(Path::new(STORY)) {
        let text = fake.read(&path).unwrap_or_default();
        moved.insert(path.to_string_lossy().into_owned(), Value::Null);
        moved.insert(
            path.to_string_lossy()
                .replace(STORY, &format!("{TICKETS}/acme-invoices/ABC-90/ABC-100")),
            json!(text),
        );
    }
    let nested = fake.with(json!({}), Value::Object(moved));
    let story = locate(&nested, CWD, "ABC-102")
        .ok()
        .expect("the nested folder is found");
    assert_eq!(story.story_key, "ABC-100");
    assert_eq!(
        story.folder,
        Path::new(TICKETS).join("acme-invoices/ABC-90/ABC-100")
    );
}

#[test]
fn outside_a_service_repo_it_says_why() {
    let fake = Fake::new();
    assert_eq!(why(&fake, ""), "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123.");
    assert_eq!(why(&fake, "ABC-500"), "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill.");
    let alone = fake.with(json!({"siblings": ["acme-platform"]}), json!({}));
    assert_eq!(
        why(&alone, "ABC-100"),
        "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
    );
    let story = locate(&fake, AWAY, "ABC-100")
        .ok()
        .expect("the story is read from its own repo");
    assert_eq!(
        (story.away, story.service.as_str(), story.story_key.as_str()),
        (true, "acme-invoices", "ABC-100")
    );
}
#[test]
fn before_a_work_md_the_subtasks_come_from_the_export_and_a_ticket_with_none_is_its_own() {
    let fake = Fake::new();
    let fresh = fake.with(
        json!({}),
        json!({format!("{STORY}/WORK.md"): null, format!("{STORY}/BRIEFING.md"): null}),
    );
    let story = locate(&fresh, CWD, "ABC-100")
        .ok()
        .expect("the export is enough");
    assert!(story.work.is_none());
    let titles: Vec<(&str, &str)> = story
        .rows
        .iter()
        .map(|r| (r["subtask"].as_str(), r["title"].as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            (
                "ABC-101",
                "[BE] Schema dry-run and optional revision in InvoiceIssued"
            ),
            ("ABC-102", "[BE] Publish revision from invoices.revision"),
            ("ABC-103", "[BE] Tests: revision reporting and non-ordering"),
        ]
    );
    assert_eq!(
        (story.story_key.as_str(), story.sx.kind.as_str()),
        ("ABC-100", "Story")
    );
    // ABC-140 has no subtasks and no WORK.md: it is its own one subtask
    let alone = locate(&fake, CWD, "ABC-140")
        .ok()
        .expect("ABC-140 has an export");
    assert_eq!(alone.subs_keys, ["ABC-140"]);
}

#[test]
fn the_repos_beside_this_one_that_carry_a_subtasks_key() {
    let fake = Fake::new();
    let keys = ["ABC-101".to_string(), "ABC-102".to_string()];
    let found = Story::found_in(&fake, Path::new(CWD), &keys);
    assert_eq!(found["ABC-101"], [Path::new("/work/acme-platform")]);
    assert!(!found.contains_key("ABC-102")); // only this repo carries it
    assert_eq!(
        Story::sibling_repo(&fake, Path::new(CWD), "platform"),
        Some(PathBuf::from("/work/acme-platform"))
    );
}

#[test]
fn the_jira_form_gives_the_card_or_why_there_is_none() {
    let ask = json!({"key": "", "seen": {"ABC-102": "2026-10-06T09:05:00+0000"}});
    let said = crate::jira::card(&Fake::new(), CWD, Path::new(TICKETS), &ask);
    assert_eq!(
        (said["ok"].clone(), said["story"].clone()),
        (json!(true), json!("ABC-100"))
    );
    assert_eq!(said["new"], 3); // ABC-102 was marked read
    let mut outside = Fake::new();
    outside.outside_git = true;
    let said = crate::jira::card(&outside, CWD, Path::new(TICKETS), &ask);
    assert_eq!(said["ok"], false);
    assert!(said["why"]
        .as_str()
        .is_some_and(|why| why.contains("not a git repository")));
    assert_eq!(
        (said["tickets"].clone(), said["new"].clone()),
        (json!([]), json!(0))
    );
}

#[test]
fn an_ask_that_is_not_json_or_a_probe_without_a_card_gives_the_usage_line() {
    let state = StateDir::new(".");
    let usage = prw_core::action::ticketboard_usage().line;
    let said = [
        crate::jira::word(&state, ".", "not json"),
        crate::jirasync::word(&state, ".", "not json"),
        crate::jirasync::word(&state, ".", "{\"card\": {\"tickets\": []}}"),
    ];
    for reply in said {
        assert_eq!(reply.expect_err("a bad ask").line, usage);
    }
}
