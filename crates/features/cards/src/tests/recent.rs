use prw_answers::recent::Doer;
use prw_answers::slices::TimelineEntry;
use prw_core::table::{Mover, Owner, StateDef, TableDef};
use prw_store::door::MoveRow;
use serde_json::Value;

use super::Recent;

fn paged(timeline: &[TimelineEntry], repo: Option<&str>, page: usize) -> Value {
    serde_json::to_value(Recent::page(timeline, repo, page)).unwrap()
}

fn state(id: &'static str, word: &'static str) -> StateDef {
    StateDef {
        id,
        word,
        owner: Owner::Nobody,
        limit: None,
        mover: Mover::End,
        end: false,
    }
}

fn table() -> TableDef {
    TableDef {
        name: "pr",
        states: vec![
            state("in_review", "In review"),
            state("check_failing", "Check failing"),
        ],
        ..TableDef::default()
    }
}

fn moved(from: &str, to: &str) -> MoveRow {
    MoveRow {
        id: 1,
        tbl: "pr".into(),
        key: "api#7".into(),
        event: "check_failed".into(),
        from: from.into(),
        to: to.into(),
        by: "check".into(),
        at: "2026-12-03T14:00:00Z".into(),
        why: String::new(),
        version: 2,
        refused: false,
    }
}

fn timeline(count: u64) -> Vec<TimelineEntry> {
    (1..=count)
        .map(|n| {
            let repo = if n % 2 == 1 { "api" } else { "web" };
            TimelineEntry {
                at: format!("2026-11-23T14:{:02}:00Z", 59 - n),
                kind: "push".into(),
                text: format!("{repo}#{n}: new head"),
                repo: repo.into(),
                url: None,
                author: None,
            }
        })
        .collect()
}

fn texts(page: &Value) -> Vec<&str> {
    page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["what"].as_str().unwrap())
        .collect()
}

#[test]
fn five_a_page_newest_first_with_the_count_of_pages() {
    let page = paged(&timeline(12), None, 1);
    assert_eq!(texts(&page).len(), 5, "{page}");
    assert_eq!(texts(&page)[0], "api#1: new head");
    assert_eq!(
        (
            page["page"].as_u64(),
            page["pages"].as_u64(),
            page["total"].as_u64()
        ),
        (Some(1), Some(3), Some(12))
    );
    let second = paged(&timeline(12), None, 2);
    assert_eq!(texts(&second)[0], "web#6: new head", "{second}");
}

#[test]
fn a_page_past_the_end_gives_the_last_and_page_zero_the_first() {
    let last = paged(&timeline(12), None, 9);
    assert_eq!(last["page"], 3, "{last}");
    assert_eq!(texts(&last), ["api#11: new head", "web#12: new head"]);
    assert_eq!(paged(&timeline(12), None, 0)["page"], 1);
}

#[test]
fn with_no_line_it_is_one_empty_page() {
    let page = paged(&[], None, 3);
    assert_eq!(
        (page["page"].as_u64(), page["pages"].as_u64()),
        (Some(1), Some(1)),
        "{page}"
    );
    assert_eq!(*page["items"].as_array().unwrap(), Vec::<Value>::new());
}

#[test]
fn the_repo_picked_narrows_the_lines_by_repo_or_by_the_name_that_starts_the_text() {
    let mut lines = timeline(6);
    lines[1] = TimelineEntry {
        at: "2026-11-23T14:00:00Z".into(),
        kind: "other".into(),
        text: "web held it".into(),
        repo: String::new(),
        url: None,
        author: None,
    };
    let page = paged(&lines, Some("web"), 1);
    assert_eq!(page["total"], 3, "{page}");
    assert!(texts(&page).contains(&"web held it"), "{page}");
    assert!(
        texts(&page).iter().all(|text| text.starts_with("web")),
        "{page}"
    );
}

#[test]
fn a_files_path_is_cut_to_the_files_name_and_the_whole_text_is_kept() {
    let lines = vec![
        TimelineEntry {
            at: "2026-11-23T14:00:00Z".into(),
            kind: "reply".into(),
            text: "api#3: reply on src/main/java/Foo.java from lena".into(),
            repo: "api".into(),
            url: None,
            author: None,
        },
        TimelineEntry {
            at: "2026-11-23T13:00:00Z".into(),
            kind: "new".into(),
            text: "acme/api#4: new PR".into(),
            repo: "api".into(),
            url: None,
            author: None,
        },
    ];
    let page = paged(&lines, None, 1);
    let first = &page["items"][0];
    assert_eq!(
        first["what"], "api#3: reply on Foo.java from lena",
        "{first}"
    );
    assert_eq!(
        first["full"],
        "api#3: reply on src/main/java/Foo.java from lena"
    );
    let second = &page["items"][1];
    assert_eq!(
        second["what"], "acme/api#4: new PR",
        "owner/name stays: {second}"
    );
    assert!(second["full"].is_null(), "{second}");
}

#[test]
fn a_line_keeps_its_kind_its_address_and_who_did_it() {
    let lines = vec![TimelineEntry {
        at: "2026-11-23T14:00:00Z".into(),
        kind: "new".into(),
        text: "api#3: new PR".into(),
        repo: "api".into(),
        url: Some("https://github.com/acme/api/pull/3".into()),
        author: Some(Doer {
            login: "lena".into(),
            name: Some("Lena Kim".into()),
            said: false,
        }),
    }];
    let item = &paged(&lines, None, 1)["items"][0];
    assert_eq!(item["kind"], "new");
    assert_eq!(item["url"], "https://github.com/acme/api/pull/3");
    assert_eq!(item["author"]["name"], "Lena Kim");
    assert_eq!(item["at"], "2026-11-23T14:00:00Z");
}

#[test]
fn each_move_of_a_pr_is_one_kind_of_line() {
    let kinds = [
        ("seen_open", "", "new"),
        ("seen_draft", "", "new"),
        ("new_head", "in_review", "push"),
        ("pushed", "pushing", "push"),
        ("change_asked", "in_review", "reply"),
        ("solved", "fixing", "resolved"),
        ("main_moved", "in_review", "main"),
        ("rebased", "behind_main", "main"),
        ("release", "held", "released"),
        ("check_failed", "in_review", "failed"),
        ("refused", "merging", "failed"),
        ("fixed", "check_failing", "recovered"),
        ("approved_and_green", "in_review", "other"),
    ];
    for (event, from, kind) in kinds {
        assert_eq!(Recent::kind_of(event, from), kind, "{event} from {from:?}");
    }
}

#[test]
fn a_path_is_cut_the_way_the_page_cuts_it() {
    use crate::filenames::FileNames;
    let cases = [
        ("on src/a/b/x.ts", "on x.ts"),
        ("acme/api", "acme/api"),
        ("see ./a/b.txt now", "see b.txt now"),
        ("web#3", "web#3"),
        ("a/b/c", "a/b/c"),
        ("src/Foo.java:12", "Foo.java:12"),
    ];
    for (text, cut) in cases {
        assert_eq!(FileNames::of(text), cut, "{text}");
    }
}

#[test]
fn a_state_change_names_each_state_in_its_words_not_its_code_name() {
    let table = table();
    assert_eq!(
        Recent::said(&moved("", "in_review"), Some(&table)),
        "api #7: New → In review (check)"
    );
    assert_eq!(
        Recent::said(&moved("in_review", "check_failing"), Some(&table)),
        "api #7: In review → Check failing (check)"
    );
    let mut ticket = moved("", "in_review");
    ticket.key = "SHOP-12".into();
    assert_eq!(
        Recent::said(&ticket, Some(&table)),
        "SHOP-12: New → In review (check)"
    );
}
