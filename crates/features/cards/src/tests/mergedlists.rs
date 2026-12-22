use prw_answers::merged::{
    Author, BranchState, DeployChip, Deployed, LaterCommits, MergedCommit, MergedFacts,
    MergedSource, Merger,
};
use prw_types::{clock, PrNumber};
use serde_json::{json, Value};

use super::MergedLists;

fn now() -> i64 {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    clock::parse("2026-11-23T14:46:00Z").unwrap()
}

fn line(repo: &str, number: u64, at: &str, by: &str) -> MergedFacts {
    MergedFacts {
        repo: repo.into(),
        number: PrNumber::new(number),
        title: format!("Title {number}"),
        branch: format!("feature/{number}"),
        branch_tip: format!("a{number:06}").parse().ok(),
        url: format!("https://github.com/acme/{repo}/pull/{number}"),
        author: Author {
            login: by.into(),
            name: String::new(),
            you: by == "me",
        },
        merged_by: Some(Merger {
            login: by.into(),
            you: by == "me",
        }),
        merged_at: clock::parse(at).unwrap(),
        ..MergedFacts::default()
    }
}

fn used_by(numbers: &[u64]) -> BranchState {
    BranchState::Used(
        numbers
            .iter()
            .map(|number| PrNumber::new(*number))
            .collect(),
    )
}

fn answer(prs: &[MergedFacts], mine: &[MergedFacts]) -> MergedSource {
    MergedSource {
        prs: prs.to_vec(),
        mine: mine.to_vec(),
    }
}

fn window(answer: &MergedSource, repo: Option<&str>) -> Value {
    serde_json::to_value(MergedLists::of_typed(answer, repo, now())).unwrap()
}

fn lists(answer: &MergedSource) -> Value {
    window(answer, None)
}

fn titles(rows: &Value) -> Vec<&str> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["title"].as_str().unwrap())
        .collect()
}

#[test]
fn a_list_with_nothing_merged_is_left_out() {
    let lists = lists(&answer(
        &[],
        &[line("web", 75, "2026-11-23T14:41:00Z", "me")],
    ));
    assert!(lists["prs"].is_null(), "{lists}");
    assert_eq!(lists["mine"]["count"], 1, "{lists}");
}

#[test]
fn the_heading_says_today_while_something_merged_today() {
    let today = line("web", 75, "2026-11-23T14:41:00Z", "sam");
    let before = line("web", 70, "2026-11-22T10:00:00Z", "sam");
    let both = lists(&answer(&[today, before.clone()], &[]));
    assert_eq!(both["prs"]["heading"], "Merged today", "{both}");
    assert_eq!(both["prs"]["count"], 1, "{both}");
    let only = lists(&answer(&[before], &[]));
    assert_eq!(only["prs"]["heading"], "Merged", "{only}");
    assert_eq!(only["prs"]["count"], 1, "{only}");
}

#[test]
fn merged_today_count_leaves_out_folded_yesterday_rows() {
    let rows = vec![
        line("web", 75, "2026-11-23T14:41:00Z", "sam"),
        line("api", 149, "2026-11-23T11:20:00Z", "alex"),
        line("web", 80, "2026-11-23T10:12:00Z", "sam"),
        line("web", 81, "2026-11-23T09:30:00Z", "sam"),
        line("web", 70, "2026-11-22T17:00:00Z", "sam"),
    ];
    let list = lists(&answer(&rows, &[]));
    assert_eq!(list["prs"]["heading"], "Merged today", "{list}");
    assert_eq!(list["prs"]["count"], 4, "{list}");
    assert_eq!(list["prs"]["olderWord"], "1 more from yesterday", "{list}");
}

#[test]
fn what_merged_before_today_folds_under_a_count_and_stands_alone_when_none_merged_today() {
    let today = line("web", 75, "2026-11-23T14:41:00Z", "sam");
    let yesterday = line("web", 70, "2026-11-22T16:00:00Z", "sam");
    let older = line("web", 60, "2026-11-20T09:00:00Z", "sam");
    let list = lists(&answer(&[today, yesterday.clone(), older.clone()], &[]));
    let prs = &list["prs"];
    assert_eq!(titles(&prs["rows"]), ["Title 75"], "{prs}");
    assert_eq!(titles(&prs["older"]), ["Title 70", "Title 60"], "{prs}");
    assert_eq!(prs["olderWord"], "2 more before today", "{prs}");

    let two = lists(&answer(
        &[
            line("web", 75, "2026-11-23T14:41:00Z", "sam"),
            yesterday.clone(),
        ],
        &[],
    ));
    assert_eq!(two["prs"]["olderWord"], "1 more from yesterday", "{two}");

    let none_today = lists(&answer(&[yesterday, older], &[]));
    let prs = &none_today["prs"];
    assert_eq!(titles(&prs["rows"]), ["Title 70", "Title 60"], "{prs}");
    assert!(prs["older"].as_array().unwrap().is_empty(), "{prs}");
    assert!(prs["olderWord"].is_null(), "{prs}");
}

#[test]
fn a_line_says_its_repo_number_who_merged_it_and_when() {
    let list = lists(&answer(
        &[line("web", 75, "2026-11-23T14:41:00Z", "sam")],
        &[line("api", 358, "2026-11-23T13:02:00Z", "me")],
    ));
    let theirs = &list["prs"]["rows"][0];
    assert_eq!(theirs["meta"], "#75 \u{b7} by sam \u{b7} 14:41", "{theirs}");
    assert_eq!(theirs["by"], "merged by sam", "{theirs}");
    assert_eq!(theirs["repo"], "web");
    assert_eq!(theirs["key"], "web#75");
    assert_eq!(theirs["url"], "https://github.com/acme/web/pull/75");
    let yours = &list["mine"]["rows"][0];
    assert_eq!(yours["meta"], "#358 \u{b7} by you \u{b7} 13:02", "{yours}");
}

#[test]
fn a_line_whose_branch_is_gone_says_so_and_offers_no_delete() {
    let gone = MergedFacts {
        state: BranchState::Deleted,
        ..line("web", 80, "2026-11-23T14:00:00Z", "sam")
    };
    let list = lists(&answer(&[gone], &[]));
    let row = &list["prs"]["rows"][0];
    assert_eq!(row["gone"], true, "{row}");
    assert!(row["delete"].is_null(), "{row}");
}

#[test]
fn a_forks_branch_is_never_offered() {
    let fork = MergedFacts {
        state: BranchState::Fork,
        ..line("web", 82, "2026-11-23T14:00:00Z", "sam")
    };
    let list = lists(&answer(&[fork], &[]));
    let row = &list["prs"]["rows"][0];
    assert!(row["delete"].is_null(), "{row}");
    assert_eq!(row["gone"], false, "{row}");
}

#[test]
fn a_branch_an_open_pr_is_on_has_a_delete_that_cannot_work_and_names_those_prs() {
    let used = MergedFacts {
        state: used_by(&[231, 233]),
        ..line("web", 149, "2026-11-23T11:20:00Z", "sam")
    };
    let list = lists(&answer(&[used], &[]));
    let delete = &list["prs"]["rows"][0]["delete"];
    assert_eq!(delete["state"], "used", "{delete}");
    assert_eq!(
        delete["tip"],
        "#231, #233 are open on feature/149: deleting it would close those PRs on GitHub.",
        "{delete}"
    );
    let one = MergedFacts {
        state: used_by(&[231]),
        ..line("web", 149, "2026-11-23T11:20:00Z", "sam")
    };
    let list = lists(&answer(&[one], &[]));
    assert_eq!(
        list["prs"]["rows"][0]["delete"]["tip"],
        "#231 is open on feature/149: deleting it would close that PR on GitHub."
    );
}

#[test]
fn delete_branch_asks_first_and_names_the_branch_the_repo_and_the_commits_pushed_after_the_merge() {
    let plain = line("web", 75, "2026-11-23T14:41:00Z", "sam");
    let commit = |sha: &str, title: &str| MergedCommit {
        sha: sha.parse().unwrap(),
        title: title.into(),
    };
    let pushed = MergedFacts {
        later: LaterCommits {
            commits: vec![
                commit("a1b2c3d", "Fix the typo"),
                commit("e4f5a6b", "Add a test"),
            ],
            more: false,
        },
        ..line("web", 76, "2026-11-23T14:30:00Z", "sam")
    };
    let list = lists(&answer(&[plain, pushed], &[]));
    let one = &list["prs"]["rows"][0]["delete"];
    assert_eq!(one["state"], "offer", "{one}");
    assert_eq!(one["label"], "Delete branch", "{one}");
    assert_eq!(one["ask"]["title"], "Delete feature/75 on GitHub?");
    assert_eq!(one["ask"]["yes"], "Delete branch");
    assert_eq!(
        one["ask"]["lines"],
        json!(["Deletes the remote branch of web #75 only: your local branch and the PR stay."])
    );
    let two = &list["prs"]["rows"][1]["delete"];
    assert_eq!(two["label"], "Delete branch \u{b7} 2 new commits", "{two}");
    assert_eq!(
        two["ask"]["lines"],
        json!([
            "Deletes the remote branch of web #76 only: your local branch and the PR stay.",
            "Pushed to it after the merge, deleted with it:",
            "a1b2c3d Fix the typo",
            "e4f5a6b Add a test"
        ])
    );
}

#[test]
fn a_branch_that_could_not_be_deleted_shows_why_under_its_line() {
    let refused = MergedFacts {
        refused: Some("Protected branch (HTTP 422)".into()),
        ..line("web", 81, "2026-11-23T14:00:00Z", "sam")
    };
    let list = lists(&answer(&[refused], &[]));
    assert_eq!(
        list["prs"]["rows"][0]["refused"],
        "feature/81 not deleted: Protected branch (HTTP 422)"
    );
}

#[test]
fn delete_merged_branches_lists_each_branch_it_deletes_and_each_it_keeps_with_why() {
    let list = lists(&answer(
        &[
            line("web", 75, "2026-11-23T14:41:00Z", "sam"),
            MergedFacts {
                state: used_by(&[231]),
                ..line("web", 149, "2026-11-23T11:20:00Z", "sam")
            },
            MergedFacts {
                state: BranchState::Fork,
                ..line("web", 82, "2026-11-23T10:00:00Z", "sam")
            },
            MergedFacts {
                state: BranchState::Deleted,
                ..line("web", 80, "2026-11-23T09:00:00Z", "sam")
            },
            line("api", 12, "2026-11-23T08:00:00Z", "sam"),
        ],
        &[],
    ));
    let bulk = &list["prs"]["bulk"];
    assert_eq!(
        bulk["title"], "Delete 2 merged branches on GitHub?",
        "{bulk}"
    );
    assert_eq!(bulk["yes"], "Delete 2 branches", "{bulk}");
    assert_eq!(
        bulk["lines"],
        json!([
            "feature/75 \u{b7} feature/12",
            "Kept: feature/149, an open PR is on it; feature/82, it lives in a fork."
        ]),
        "{bulk}"
    );
    assert_eq!(
        bulk["prs"],
        json!([{"repo": "web", "pr": 75, "tip": "a000075"}, {"repo": "api", "pr": 12, "tip": "a000012"}]),
        "{bulk}"
    );
}

#[test]
fn two_lines_of_one_branch_delete_it_once() {
    let second = MergedFacts {
        branch: "feature/75".into(),
        ..line("web", 76, "2026-11-23T14:00:00Z", "sam")
    };
    let list = lists(&answer(
        &[line("web", 75, "2026-11-23T14:41:00Z", "sam"), second],
        &[],
    ));
    assert_eq!(
        list["prs"]["bulk"]["prs"],
        json!([{"repo": "web", "pr": 75, "tip": "a000075"}])
    );
    assert_eq!(list["prs"]["bulk"]["yes"], "Delete 1 branch");
    assert_eq!(
        list["prs"]["bulk"]["title"],
        "Delete 1 merged branch on GitHub?"
    );
}

#[test]
fn with_no_branch_to_delete_there_is_no_bulk_button() {
    let gone = MergedFacts {
        state: BranchState::Deleted,
        ..line("web", 80, "2026-11-23T14:00:00Z", "sam")
    };
    let list = lists(&answer(&[gone], &[]));
    assert!(list["prs"]["bulk"].is_null(), "{list}");
}

#[test]
fn the_repo_picked_narrows_both_lists() {
    let answer = answer(
        &[
            line("web", 75, "2026-11-23T14:41:00Z", "sam"),
            line("api", 12, "2026-11-23T14:00:00Z", "sam"),
        ],
        &[line("api", 358, "2026-11-23T13:02:00Z", "me")],
    );
    let list = window(&answer, Some("web"));
    assert_eq!(titles(&list["prs"]["rows"]), ["Title 75"], "{list}");
    assert!(list["mine"].is_null(), "no line of yours in web: {list}");
    assert_eq!(list["prs"]["count"], 1, "{list}");
}

#[test]
fn an_older_line_says_the_day_with_its_time() {
    let list = lists(&answer(
        &[
            line("web", 75, "2026-11-23T14:41:00Z", "sam"),
            line("web", 70, "2026-11-22T16:00:00Z", "sam"),
            line("web", 60, "2026-11-20T09:00:00Z", "sam"),
        ],
        &[],
    ));
    assert_eq!(
        list["prs"]["older"][0]["meta"],
        "#70 \u{b7} by sam \u{b7} yesterday 16:00"
    );
    assert_eq!(
        list["prs"]["older"][1]["meta"],
        "#60 \u{b7} by sam \u{b7} Fri 09:00"
    );
}

#[test]
fn mine_rows_carry_their_deploy_chips() {
    let chips = json!([{"name": "dev", "state": "yes", "why": ""}]);
    let row = MergedFacts {
        deploys: vec![DeployChip {
            name: "dev".into(),
            state: Deployed::Yes,
            why: String::new(),
        }],
        ..line("web", 75, "2026-11-23T14:41:00Z", "me")
    };
    let lists = lists(&answer(&[], &[row]));
    assert_eq!(lists["mine"]["rows"][0]["deploys"], chips, "{lists}");
}

#[test]
fn merged_row_names_author_with_name_or_login_when_author_merged_it() {
    let named = MergedFacts {
        author: Author {
            login: "sam".into(),
            name: "Sam Lee".into(),
            you: false,
        },
        ..line("web", 75, "2026-11-23T14:41:00Z", "sam")
    };
    let login_only = MergedFacts {
        author: Author {
            login: "Sam".into(),
            name: String::new(),
            you: false,
        },
        ..line("web", 76, "2026-11-23T14:41:00Z", "sam")
    };
    let list = lists(&answer(&[named, login_only], &[]));
    assert_eq!(
        list["prs"]["rows"][0]["meta"], "#75 \u{b7} by Sam Lee \u{b7} 14:41",
        "{list}"
    );
    assert_eq!(
        list["prs"]["rows"][1]["meta"], "#76 \u{b7} by Sam \u{b7} 14:41",
        "{list}"
    );
}

#[test]
fn merged_row_names_both_author_and_merger_when_they_differ() {
    let row = MergedFacts {
        author: Author {
            login: "sam".into(),
            name: "Sam Lee".into(),
            you: false,
        },
        ..line("web", 75, "2026-11-23T14:41:00Z", "lena")
    };
    let list = lists(&answer(&[row], &[]));
    assert_eq!(
        list["prs"]["rows"][0]["meta"], "#75 \u{b7} by Sam Lee \u{b7} merged by lena \u{b7} 14:41",
        "{list}"
    );
    assert_eq!(list["prs"]["rows"][0]["by"], "merged by lena", "{list}");
}

#[test]
fn merged_row_uses_you_for_author_and_merger_when_either_is_me() {
    let mine_by_sam = MergedFacts {
        author: Author {
            login: "me".into(),
            name: "Me".into(),
            you: true,
        },
        merged_by: Some(Merger {
            login: "sam".into(),
            you: false,
        }),
        ..line("api", 358, "2026-11-23T13:02:00Z", "sam")
    };
    let mine_by_me = MergedFacts {
        author: Author {
            login: "me".into(),
            name: "Me".into(),
            you: true,
        },
        merged_by: Some(Merger {
            login: "me".into(),
            you: true,
        }),
        ..line("api", 359, "2026-11-23T13:02:00Z", "me")
    };
    let theirs_by_me = MergedFacts {
        author: Author {
            login: "sam".into(),
            name: "Sam Lee".into(),
            you: false,
        },
        merged_by: Some(Merger {
            login: "me".into(),
            you: true,
        }),
        ..line("web", 75, "2026-11-23T14:41:00Z", "me")
    };
    let list = lists(&answer(&[theirs_by_me], &[mine_by_sam, mine_by_me]));
    assert_eq!(
        list["mine"]["rows"][0]["meta"], "#358 \u{b7} by you \u{b7} merged by sam \u{b7} 13:02",
        "{list}"
    );
    assert_eq!(
        list["mine"]["rows"][1]["meta"], "#359 \u{b7} by you \u{b7} 13:02",
        "{list}"
    );
    assert_eq!(
        list["prs"]["rows"][0]["meta"], "#75 \u{b7} by Sam Lee \u{b7} merged by you \u{b7} 14:41",
        "{list}"
    );
}
