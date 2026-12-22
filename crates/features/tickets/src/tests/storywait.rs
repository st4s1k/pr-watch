use std::path::PathBuf;

use super::*;
use prw_core::githost::{CheckRun, MockGitHost};
use prw_pr::engine::PR;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store;
use prw_types::fresh_dir;
use serde_json::json;

#[test]
fn running_wait_formats_queued_running_and_missing_started() {
    std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
    let now = clock::parse("2026-11-16T15:02:00Z").unwrap();
    let job = |name: &str, status: &str, url: &str, started: &str| Wait::Running {
        sha: "6cb88fb".into(),
        name: name.into(),
        status: status.into(),
        url: url.into(),
        started: started.into(),
    };

    assert_eq!(
        job(
            "test",
            "queued",
            "https://ci.test/run/1",
            "2026-11-16T14:47:00Z"
        )
        .said(now),
        (
            "Waits for main's run of 6cb88fb · its test job queued since 14:47".into(),
            "https://ci.test/run/1".into(),
        )
    );
    assert_eq!(
        job(
            "test",
            "in_progress",
            "https://ci.test/run/2",
            "2026-11-15T23:50:00Z"
        )
        .said(now),
        (
            "Waits for main's run of 6cb88fb · its test job running since yesterday 23:50".into(),
            "https://ci.test/run/2".into(),
        )
    );
    assert_eq!(
        job("build", "in_progress", "https://ci.test/run/3", "").said(now),
        (
            "Waits for main's run of 6cb88fb · its build job running".into(),
            "https://ci.test/run/3".into(),
        )
    );
    assert_eq!(
        job("", "queued", "", "").said(now),
        ("Waits for main's run of 6cb88fb.".into(), String::new())
    );

    std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
}

const MERGE: &str = "6cb88fb0123456";
const LATER: &str = "b168def0123456";
const NOW: i64 = 1_000_000;

struct MergedStory {
    root: PathBuf,
    dir: StateDir,
    conn: Db,
}

impl MergedStory {
    fn new(name: &str) -> MergedStory {
        let root = fresh_dir(name);
        let dir = StateDir::new(&root);
        std::fs::write(
            dir.config(),
            json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
        )
        .unwrap();
        let conn = store::open(&dir.db()).unwrap();
        let pic = Picture {
            key: "orders#10".into(),
            mine: true,
            ticket: "PRJ-1".parse().ok(),
            merged: true,
            closed: true,
            merged_at: "2026-11-16T14:00:00Z".into(),
            merge_commit: MERGE.parse().ok(),
            ..Picture::default()
        };
        keep::Keep::on(&conn)
            .put_picture(PR, "orders#10", NOW, &serde_json::to_string(&pic).unwrap())
            .unwrap();
        MergedStory { root, dir, conn }
    }

    fn main_was(&self, state: &str, commit: &str, read_at: &str, error: Option<&str>) {
        let note = json!({
            "state": state,
            "commit": commit,
            "failing": [{"name": "kept lint", "url": "https://ci.test/run/7"}],
            "going": [{
                "name": "kept test",
                "status": "in_progress",
                "url": "https://ci.test/run/8",
                "started": "2026-11-16T14:01:00Z",
            }],
            "readAt": read_at,
            "error": error,
        });
        keep::Keep::on(&self.conn)
            .note_put("main-ci", "orders", &note.to_string())
            .unwrap();
    }

    fn wait(&self, reads: Option<&dyn GitHost>) -> Option<Wait> {
        let read = json!({"rows": [{"key": "PRJ-1"}]});
        Wait::of(&self.dir, &self.conn, reads, &read, "PRJ-1", NOW)
    }

    fn wait_after_calls(&self, calls: usize) -> Option<Wait> {
        let mut reads = MockGitHost::new();
        reads
            .expect_check_runs()
            .withf(|_, commit| commit == MERGE)
            .times(calls)
            .returning(|_, _| {
                Ok(vec![CheckRun {
                    name: Some("build".into()),
                    status: "completed".into(),
                    conclusion: "failure".into(),
                    ..CheckRun::default()
                }])
            });
        self.wait(Some(&reads))
    }

    fn wait_with_no_call(&self) -> Option<Wait> {
        self.wait_after_calls(0)
    }

    fn holds_on_the_run_github_names(&self, case: &str) {
        let wait = self.wait_after_calls(1);
        assert!(
            matches!(
                wait,
                Some(Wait::Red { ref name, ref sha, .. }) if name == "build" && sha == "6cb88fb"
            ),
            "{case}"
        );
    }
}

impl Drop for MergedStory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn wait_of_reads_main_runs_through_prreads_and_reports_missing_gh_as_unread() {
    let story = MergedStory::new("prw-storywait");
    assert!(matches!(story.wait(None), Some(Wait::Unread(_))));
    story.holds_on_the_run_github_names("no note of main");
}

#[test]
fn a_green_run_of_main_just_read_ends_the_wait_with_no_call() {
    let story = MergedStory::new("prw-storywait-green");
    story.main_was("green", MERGE, "2026-11-16T14:00:05Z", None);
    assert!(story.wait_with_no_call().is_none(), "the merge commit");
    story.main_was("green", LATER, "2026-11-16T14:01:00Z", None);
    assert!(story.wait_with_no_call().is_none(), "a later commit");
}

#[test]
fn a_red_run_of_the_merge_commit_just_read_is_named_with_no_call() {
    let story = MergedStory::new("prw-storywait-red");
    story.main_was("red", MERGE, "2026-11-16T14:02:00Z", None);
    let Some(Wait::Red { name, url, sha }) = story.wait_with_no_call() else {
        panic!("the story waits on the red run");
    };
    assert_eq!(name, "kept lint");
    assert_eq!(url, "https://ci.test/run/7");
    assert_eq!(sha, "6cb88fb");
}

#[test]
fn a_running_run_of_the_merge_commit_just_read_is_named_with_no_call() {
    let story = MergedStory::new("prw-storywait-running");
    story.main_was("running", MERGE, "2026-11-16T14:02:00Z", None);
    let Some(Wait::Running {
        sha,
        name,
        status,
        url,
        started,
    }) = story.wait_with_no_call()
    else {
        panic!("the story waits on the running job");
    };
    assert_eq!(sha, "6cb88fb");
    assert_eq!(name, "kept test");
    assert_eq!(status, "in_progress");
    assert_eq!(url, "https://ci.test/run/8");
    assert_eq!(started, "2026-11-16T14:01:00Z");
}

#[test]
fn a_read_of_main_that_says_nothing_of_the_merge_asks_github_once() {
    let story = MergedStory::new("prw-storywait-asks");
    let two_minutes_on = "2026-11-16T14:02:00Z";
    story.main_was("red", LATER, two_minutes_on, None);
    story.holds_on_the_run_github_names("another commit is red");
    story.main_was("running", LATER, two_minutes_on, None);
    story.holds_on_the_run_github_names("another commit is running");
    story.main_was("green", LATER, "2026-11-16T14:00:59Z", None);
    story.holds_on_the_run_github_names("green, read 59 s after the merge");
    story.main_was("red", MERGE, two_minutes_on, Some("HTTP 502"));
    story.holds_on_the_run_github_names("the last read of main failed");
}
