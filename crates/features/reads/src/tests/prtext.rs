use prw_core::githost::MockGitHost;
use prw_core::githost::{
    Check, Detail, FileChange, LineComment, Remark, RunJob, Summary, Verdict, WorkflowRun,
};
use prw_core::session::Tool;
use prw_types::settings::Repo;
use std::fmt::Write as _;
use std::time::Duration;

use super::PrText;

fn orders() -> Repo {
    Repo {
        me: "me".parse().ok(),
        ..Repo::at("", "acme/orders".parse().unwrap())
    }
}

fn long_diff() -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads.expect_diff().returning(|_, _| {
        Ok((1..=728).fold(String::new(), |mut out, n| {
            let _ = writeln!(out, "+line {n}");
            out
        }))
    });
    reads
}

fn diff_from(from: &str) -> Result<String, (u8, String)> {
    diff_for(Tool::PrWatch, from)
}

fn diff_for(tool: Tool, from: &str) -> Result<String, (u8, String)> {
    let (repo, reads) = (orders(), long_diff());
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool,
    };
    text.diff("190", Some(from))
        .map_err(|why| (why.code, why.line))
}

#[test]
fn a_long_diff_is_cut_with_the_word_that_reads_the_rest() {
    let first = diff_for(Tool::PrWatch, "1").expect("the first page");
    assert!(first.ends_with(
        "+line 400\n[cut at 400 of 728 lines; read the rest with `pr-watch read pr orders 190 diff 401`]\n"
    ), "{first}");
    let delivery = diff_for(Tool::TicketWorkflow, "1").expect("the delivery page");
    assert!(delivery.ends_with(
        "+line 400\n[cut at 400 of 728 lines; read the rest with `ticket-workflow read pr orders 190 diff 401`]\n"
    ), "{delivery}");
}

#[test]
fn the_rest_of_the_diff_starts_at_the_line_asked_and_says_where_it_ends() {
    let rest = diff_from("401").expect("the second page");
    assert!(rest.starts_with("+line 401\n"), "{rest}");
    assert!(
        rest.ends_with("+line 728\n[end of the diff (728 lines)]\n"),
        "{rest}"
    );
}

#[test]
fn a_line_past_the_diff_or_no_number_is_a_usage_error() {
    for from in ["801", "x", "0"] {
        let (code, line) = diff_from(from).expect_err(from);
        assert_eq!(code, 2, "{line}");
    }
}

#[test]
fn a_jobs_log_is_written_whole_with_its_line_count() {
    let (repo, mut reads) = (orders(), MockGitHost::new());
    reads
        .expect_job_log()
        .returning(|_, _| Ok("one\n\x1b[31mtwo\x1b[0m\nthree\n".into()));
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    let file = std::env::temp_dir().join(format!("prw-reads-{}-x.log", std::process::id()));
    let path = file.to_str().expect("a path");

    let said = text.job("671598", path).map_err(|why| why.line);
    let kept = std::fs::read_to_string(&file);
    let _ = std::fs::remove_file(&file);

    assert_eq!(said, Ok(format!("acme/orders\n{path}: 3 lines\n")));
    assert_eq!(kept.expect("the file"), "one\n\x1b[31mtwo\x1b[0m\nthree\n");
    assert_eq!(text.job("67a", path).map_err(|why| why.code), Err(2));
}

fn verdict(by: &str, state: &str, body: &str) -> Verdict {
    Verdict {
        id: 0,
        by: by.into(),
        state: state.into(),
        body: body.into(),
    }
}

fn check(name: &str, conclusion: &str) -> Check {
    Check {
        name: name.into(),
        conclusion: conclusion.into(),
        ..Check::default()
    }
}

fn a_host_with(detail: Detail) -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads
        .expect_detail()
        .returning(move |_, _| Ok(detail.clone()));
    reads
}

fn a_pr() -> MockGitHost {
    let detail = Detail {
        summary: Summary {
            state: "OPEN".into(),
            author: "ann".into(),
            base: "main".into(),
            body: "  Adds totals.\n".into(),
            requested: Vec::new(),
        },
        title: "Add totals".into(),
        head: "PRJ-1-totals".into(),
        files: vec![FileChange {
            path: "a.rs".into(),
            added: 3,
            removed: 1,
        }],
        comments: vec![Remark {
            id: 0,
            by: "carl".into(),
            body: "Nice. ".into(),
        }],
        reviews: vec![
            verdict("bob", "APPROVED", ""),
            verdict("dan", "CHANGES_REQUESTED", "Add a test."),
        ],
        checks: vec![check("build", "FAILURE"), check("lint", "SUCCESS")],
        ..Detail::default()
    };
    let mut reads = MockGitHost::new();
    reads
        .expect_detail()
        .withf(|repo, n| repo.repo.as_str() == "acme/orders" && *n == prw_types::PrNumber::new(167))
        .returning(move |_, _| Ok(detail.clone()));
    reads.expect_diff().returning(|_, _| Ok("+a\n".into()));
    reads.expect_line_comments().returning(|_, _| {
        Ok(vec![LineComment {
            id: 0,
            review: 0,
            path: "a.rs".into(),
            line: 12,
            by: "bob".into(),
            body: "Why?".into(),
        }])
    });
    reads
}

#[test]
fn the_pr_text_holds_the_head_the_body_the_files_the_checks_the_diff_and_who_said_what() {
    let (repo, reads) = (orders(), a_pr());
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    assert_eq!(
        text.pr("167").expect("the text").0,
        "orders #167 · Add totals\nstate: OPEN · author: ann · branch: PRJ-1-totals → main\n\n\
         Adds totals.\n\nchanged files:\n  a.rs +3 -1\n\nchecks:\n  failing: build (FAILURE)\n\n\
         diff:\n+a\n\ncomments:\n  carl: Nice.\n  dan (CHANGES_REQUESTED): Add a test.\n\n\
         threads:\n  a.rs:12 bob: Why?\n"
    );
}

#[test]
fn the_facts_text_names_each_review_and_thread_without_its_words() {
    let (repo, reads) = (orders(), a_pr());
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    assert_eq!(
        text.facts("167").expect("the text"),
        "orders #167 · Add totals\nstate: OPEN · author: ann · branch: PRJ-1-totals → main\n\n\
         changed files:\n  a.rs +3 -1\n\nchecks:\n  failing: build (FAILURE)\n\nreviews:\n  \
         bob (APPROVED)\n  dan (CHANGES_REQUESTED)\n\nthreads:\n  a.rs:12 bob\n"
    );
}

fn facts_of(detail: Detail) -> String {
    let (repo, mut reads) = (orders(), a_host_with(detail));
    reads
        .expect_line_comments()
        .returning(|_, _| Ok(Vec::new()));
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    text.facts("167").expect("the facts")
}

#[test]
fn a_check_that_never_started_is_listed_as_failing() {
    let out = facts_of(Detail {
        checks: vec![check("build", "STARTUP_FAILURE"), check("lint", "SUCCESS")],
        ..Detail::default()
    });
    assert!(
        out.contains("\nchecks:\n  failing: build (STARTUP_FAILURE)\n\n"),
        "{out}"
    );
}

fn facts_with_files(listed: usize, counted: u64) -> String {
    facts_of(Detail {
        files: (1..=listed)
            .map(|n| FileChange {
                path: format!("f{n}.rs"),
                added: 1,
                removed: 0,
            })
            .collect(),
        files_counted: counted,
        ..Detail::default()
    })
}

#[test]
fn a_cut_list_of_changed_files_says_so_on_its_last_line() {
    let cut = facts_with_files(100, 240);
    assert!(
        cut.contains(
            "  f100.rs +1 -0\n  [the first 100 of 240 files; the diff has them all]\n\nchecks:"
        ),
        "{cut}"
    );
    let whole = facts_with_files(2, 2);
    assert!(whole.contains("  f2.rs +1 -0\n\nchecks:"), "{whole}");
}

#[test]
fn unpaged_diff_returns_all_lines_without_cut_banner() {
    let (repo, reads) = (orders(), long_diff());
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    let diff = text.diff("190", None).expect("whole diff");
    assert_eq!(diff.lines().count(), 728);
    assert!(!diff.contains("[cut at"), "{diff}");
}

#[test]
fn detail_head_shows_oid_merge_state_draft_merged_at_and_url_when_set() {
    let detail = Detail {
        summary: Summary {
            state: "MERGED".into(),
            author: "ann".into(),
            base: "main".into(),
            body: String::new(),
            requested: Vec::new(),
        },
        title: "Done".into(),
        head: "feat".into(),
        head_oid: "abc123".into(),
        draft: true,
        merged_at: Some("2026-12-01T10:00:00Z".into()),
        url: "https://github.com/acme/orders/pull/5".into(),
        merge_state: "CLEAN".into(),
        ..Detail::default()
    };
    let out = facts_of(detail);
    assert!(
        out.contains("head: abc123 · merge: CLEAN · draft · merged: 2026-12-01T10:00:00Z"),
        "{out}"
    );
    assert!(
        out.contains("url: https://github.com/acme/orders/pull/5"),
        "{out}"
    );
}

#[test]
fn checks_filters_required_and_watches_until_settled() {
    let (repo, mut reads) = (orders(), MockGitHost::new());
    let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let seen = std::sync::Arc::clone(&calls);
    reads.expect_detail().returning(move |_, _| {
        let count = seen.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (req_status, req_conclusion) = if count == 0 {
            ("IN_PROGRESS", "")
        } else {
            ("COMPLETED", "SUCCESS")
        };
        Ok(Detail {
            checks: vec![
                Check {
                    name: "req".into(),
                    status: req_status.into(),
                    conclusion: req_conclusion.into(),
                    url: "https://ci/1".into(),
                    required: true,
                },
                Check {
                    name: "opt".into(),
                    status: "COMPLETED".into(),
                    conclusion: "FAILURE".into(),
                    url: "https://ci/2".into(),
                    required: false,
                },
            ],
            ..Detail::default()
        })
    });
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    let out = text
        .checks("7", true, true, Duration::ZERO)
        .expect("checks");
    assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 2);
    assert_eq!(out, "req: SUCCESS (required) · https://ci/1\n");
}

#[test]
fn runs_run_jobs_run_log_comments_and_repo_comments_format_output() {
    let (repo, mut reads) = (orders(), MockGitHost::new());
    reads.expect_workflow_runs().returning(|_, _| {
        Ok(vec![WorkflowRun {
            id: "10".into(),
            name: "CI".into(),
            status: "completed".into(),
            conclusion: "failure".into(),
            attempt: 2,
            head_sha: "aaa".into(),
            base_sha: "bbb".into(),
            event: "pull_request".into(),
        }])
    });
    reads.expect_run_jobs().returning(|_, _, _| {
        Ok(vec![
            RunJob {
                id: "101".into(),
                name: "test".into(),
                status: "completed".into(),
                conclusion: "FAILURE".into(),
                attempt: 2,
            },
            RunJob {
                id: "102".into(),
                name: "lint".into(),
                status: "completed".into(),
                conclusion: "SUCCESS".into(),
                attempt: 2,
            },
        ])
    });
    reads
        .expect_job_log()
        .withf(|_, id| id == "101")
        .returning(|_, _| Ok("boom\n".into()));
    reads.expect_repo_comments().returning(|_, _| {
        Ok(vec![LineComment {
            id: 0,
            review: 0,
            path: "a.rs".into(),
            line: 9,
            by: "bob".into(),
            body: "x".repeat(350),
        }])
    });
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    assert!(text
        .runs(&prw_core::githost::RunFilter::default())
        .unwrap()
        .contains("10 · CI · failure · attempt 2"));
    assert!(text
        .run_jobs("10", Some(2))
        .unwrap()
        .contains("101 · test · FAILURE · attempt 2"));
    let file = std::env::temp_dir().join(format!("prw-reads-{}-run.log", std::process::id()));
    let path = file.to_str().unwrap();
    let said = text.run_log("10", path).unwrap();
    let kept = std::fs::read_to_string(&file).unwrap();
    let _ = std::fs::remove_file(&file);
    assert_eq!(said, format!("{path}: 2 lines\n"));
    assert_eq!(kept, "=== test (101)\nboom\n");
    let comments = text.repo_comments(1).unwrap();
    assert_eq!(comments, format!("a.rs:9 bob: {}\n", "x".repeat(300)));
}

fn run_log_with_no_failed_job(jobs: Vec<RunJob>, file: &str) -> (Result<String, String>, bool) {
    let (repo, mut reads) = (orders(), MockGitHost::new());
    reads
        .expect_run_jobs()
        .returning(move |_, _, _| Ok(jobs.clone()));
    reads.expect_job_log().never();
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    let file = std::env::temp_dir().join(format!("prw-reads-{}-{file}", std::process::id()));
    let said = text
        .run_log("10", file.to_str().unwrap())
        .map_err(|e| e.to_string());
    let written = file.exists();
    let _ = std::fs::remove_file(&file);
    (said, written)
}

#[test]
fn run_log_of_a_run_with_no_failed_job_names_each_job_and_writes_no_file() {
    let job = |name: &str, status: &str, conclusion: &str| RunJob {
        id: format!("id-{name}"),
        name: name.into(),
        status: status.into(),
        conclusion: conclusion.into(),
        attempt: 1,
    };
    let (said, written) = run_log_with_no_failed_job(
        vec![
            job("build", "completed", "SUCCESS"),
            job("test", "in_progress", ""),
        ],
        "no-failed-job.log",
    );
    assert_eq!(
        said,
        Err(
            "run 10 has no failed or timed-out job (build: SUCCESS, test: in_progress): \
             no log written"
                .into()
        )
    );
    assert!(!written);
}

#[test]
fn run_log_of_a_run_with_no_jobs_says_so_and_writes_no_file() {
    let (said, written) = run_log_with_no_failed_job(vec![], "no-jobs.log");
    assert_eq!(said, Err("run 10 has no jobs: no log written".into()));
    assert!(!written);
}

#[test]
fn pr_and_comments_print_non_zero_comment_ids() {
    let detail = Detail {
        summary: Summary {
            state: "OPEN".into(),
            author: "ann".into(),
            base: "main".into(),
            body: "Body.".into(),
            requested: Vec::new(),
        },
        title: "Add ids".into(),
        head: "feat".into(),
        comments: vec![Remark {
            id: 511,
            by: "carl".into(),
            body: "Hi".into(),
        }],
        reviews: vec![Verdict {
            id: 611,
            by: "dan".into(),
            state: "CHANGES_REQUESTED".into(),
            body: "Fix this.".into(),
        }],
        ..Detail::default()
    };
    let (repo, mut reads) = (orders(), a_host_with(detail));
    reads.expect_diff().returning(|_, _| Ok(String::new()));
    reads.expect_line_comments().returning(|_, _| {
        Ok(vec![LineComment {
            id: 44,
            review: 0,
            path: "a.rs".into(),
            line: 12,
            by: "bob".into(),
            body: "Why?".into(),
        }])
    });
    reads.expect_repo_comments().returning(|_, _| {
        Ok(vec![LineComment {
            id: 44,
            review: 0,
            path: "a.rs".into(),
            line: 12,
            by: "bob".into(),
            body: "Why?".into(),
        }])
    });
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };
    let (pr, _) = text.pr("167").expect("pr");
    assert!(pr.contains("  [511] carl: Hi\n"), "{pr}");
    assert!(
        pr.contains("  [611] dan (CHANGES_REQUESTED): Fix this.\n"),
        "{pr}"
    );
    assert!(pr.contains("  [44] a.rs:12 bob: Why?\n"), "{pr}");
    assert_eq!(
        text.comments("167").expect("comments"),
        "[44] a.rs:12 bob: Why?\n"
    );
    assert_eq!(
        text.repo_comments(1).expect("repo comments"),
        "[44] a.rs:12 bob: Why?\n"
    );
}

fn a_pr_with_reads_that_fail(diff: Option<&str>, lines: Option<&str>) -> MockGitHost {
    let detail = Detail {
        summary: Summary {
            state: "OPEN".into(),
            author: "ann".into(),
            base: "main".into(),
            body: String::new(),
            requested: Vec::new(),
        },
        title: "Add totals".into(),
        head: "feat".into(),
        ..Detail::default()
    };
    let (diff, lines) = (diff.map(str::to_owned), lines.map(str::to_owned));
    let mut reads = a_host_with(detail);
    reads.expect_diff().returning(move |_, _| match &diff {
        Some(why) => Err(prw_core::HostError::Said(why.clone())),
        None => Ok(String::new()),
    });
    reads
        .expect_line_comments()
        .returning(move |_, _| match &lines {
            Some(why) => Err(prw_core::HostError::Said(why.clone())),
            None => Ok(Vec::new()),
        });
    reads
}

#[test]
fn failed_line_comments_read_is_reported_never_empty() {
    let (repo, reads) = (
        orders(),
        a_pr_with_reads_that_fail(None, Some("502 Bad Gateway")),
    );
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };

    let (pr, _) = text.pr("167").expect("pr");
    assert!(
        pr.contains("the line comments were not read: 502 Bad Gateway"),
        "{pr}"
    );
    let facts = text.facts("167").expect("facts");
    assert!(
        facts.contains("the line comments were not read: 502 Bad Gateway"),
        "{facts}"
    );
    let err = text.comments("167").expect_err("comments err");
    assert!(
        err.line
            .contains("the line comments were not read: 502 Bad Gateway"),
        "{}",
        err.line
    );
}

#[test]
fn a_diff_that_was_not_read_is_reported_never_left_out() {
    let (repo, reads) = (
        orders(),
        a_pr_with_reads_that_fail(
            Some("406 the diff exceeded the maximum number of lines"),
            None,
        ),
    );
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
        tool: Tool::PrWatch,
    };

    let (pr, _) = text.pr("167").expect("pr");

    assert!(
        pr.contains("the diff was not read: 406 the diff exceeded the maximum number of lines"),
        "a failed diff read left the diff out without a word:\n{pr}"
    );
}
