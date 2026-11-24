use serde_json::json;

use super::*;

fn waits(read: &str, reads: usize) -> Vec<i64> {
    let mut now = fresh();
    let mut seen = vec![wait_of(&now, read)];
    for _ in 0..reads {
        now = next(Some(now), Some(read), false);
        seen.push(wait_of(&now, read));
    }
    seen
}

fn wait_of(pace: &Pace, read: &str) -> i64 {
    match read {
        "github" => pace.github,
        "jira" => pace.jira,
        _ => pace.urls,
    }
}

#[test]
fn github_and_jira_wait_30_s_then_double_to_15_min() {
    for read in ["github", "jira"] {
        let seen: Vec<i64> = waits(read, 8).iter().map(|ms| ms / 1000).collect();
        assert_eq!(seen, [30, 60, 120, 240, 480, 900, 900, 900, 900], "{read}");
    }
    assert_eq!(MAX_MS, 15 * 60 * 1000);
}

#[test]
fn the_urls_wait_2_min_then_double_to_15_min() {
    let seen: Vec<i64> = waits("urls", 5).iter().map(|ms| ms / 60_000).collect();
    assert_eq!(seen, [2, 4, 8, 15, 15, 15]);
}

#[test]
fn each_reader_grows_on_its_own() {
    let mut now = fresh();
    for read in ["jira", "jira", "github", "urls"] {
        now = next(Some(now), Some(read), false);
    }
    assert_eq!(
        now,
        Pace {
            github: 60_000,
            jira: 120_000,
            urls: 240_000
        }
    );
}

#[test]
fn a_change_by_any_reader_sets_all_three_back() {
    let mut quiet = fresh();
    for _ in 0..7 {
        for read in ["github", "jira", "urls"] {
            quiet = next(Some(quiet), Some(read), false);
        }
    }
    assert_eq!(
        quiet,
        Pace {
            github: MAX_MS,
            jira: MAX_MS,
            urls: MAX_MS
        }
    );
    for read in ["github", "jira", "urls"] {
        assert_eq!(next(Some(quiet), Some(read), true), fresh(), "{read}");
    }
}

#[test]
fn a_quiet_day_stays_at_15_min_and_a_change_ends_it() {
    let mut now = fresh();
    let mut passed = 0;
    while passed < 24 * 3600 * 1000 {
        now = next(Some(now), Some("jira"), false);
        passed += now.jira;
    }
    assert_eq!(now.jira, MAX_MS);
    assert_eq!(next(Some(now), Some("jira"), true).jira, BASE_MS);
}

#[test]
fn the_cache_is_30_s_or_just_under_the_wait() {
    let kept: Vec<i64> = [BASE_MS, 60_000, 120_000, MAX_MS].map(keep_s).to_vec();
    assert_eq!(kept, [30, 58, 118, 898]);
    assert_eq!(keep_s(45_500), 44);
}

#[test]
fn no_pace_or_no_read_is_the_lowest() {
    let quiet = Pace {
        github: MAX_MS,
        jira: 240_000,
        urls: MAX_MS,
    };
    assert_eq!(next(None, Some("jira"), false), fresh());
    assert_eq!(next(Some(quiet), None, false), fresh());
    assert_eq!(next(Some(quiet), Some("mail"), false), fresh());
    assert_eq!(
        fresh(),
        Pace {
            github: 30_000,
            jira: 30_000,
            urls: 120_000
        }
    );
}

#[test]
fn the_word_reads_the_ask_and_answers_the_three_waits() {
    let ask = |pace: serde_json::Value, read: serde_json::Value, changed: bool| {
        word(&json!({"pace": pace, "read": read, "changed": changed}).to_string())
    };
    let quiet = json!({"github": 30000, "jira": 60000, "urls": 120000});
    assert_eq!(
        ask(quiet.clone(), json!("jira"), false).expect("a pace"),
        "{\"github\":30000,\"jira\":120000,\"urls\":120000}\n"
    );
    assert_eq!(
        ask(quiet.clone(), json!("urls"), true).expect("a pace"),
        "{\"github\":30000,\"jira\":30000,\"urls\":120000}\n"
    );
    assert_eq!(
        ask(json!(null), json!(null), false).expect("a pace"),
        "{\"github\":30000,\"jira\":30000,\"urls\":120000}\n"
    );
}

#[test]
fn a_missing_number_counts_as_its_base() {
    let said =
        word(r#"{"pace": {"github": 60000}, "read": "urls", "changed": false}"#).expect("a pace");
    assert_eq!(said, "{\"github\":60000,\"jira\":30000,\"urls\":240000}\n");
    let bare = word(r#"{"pace": {}, "read": "github", "changed": false}"#).expect("a pace");
    assert_eq!(bare, "{\"github\":60000,\"jira\":30000,\"urls\":120000}\n");
}

#[test]
fn an_ask_that_is_not_json_is_a_wrong_call() {
    assert!(matches!(word("not json"), Err(Error::WrongCall)));
}
