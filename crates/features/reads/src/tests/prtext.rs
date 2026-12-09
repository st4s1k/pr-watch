use prw_core::githost::MockGitHost;
use prw_core::githost::{Check, Detail, FileChange, LineComment, Remark, Summary, Verdict};
use prw_core::session::Tool;
use prw_types::settings::Repo;
use std::fmt::Write as _;

use super::PrText;

fn orders() -> Repo {
    Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: "me".parse().ok(),
        folder: String::new(),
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
    text.diff("190", from).map_err(|why| (why.code, why.line))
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

    assert_eq!(said, Ok(format!("gh -R acme/orders\n{path}: 3 lines\n")));
    assert_eq!(kept.expect("the file"), "one\n\x1b[31mtwo\x1b[0m\nthree\n");
    assert_eq!(text.job("67a", path).map_err(|why| why.code), Err(2));
}

fn verdict(by: &str, state: &str, body: &str) -> Verdict {
    Verdict {
        by: by.into(),
        state: state.into(),
        body: body.into(),
    }
}

fn check(name: &str, conclusion: &str) -> Check {
    Check {
        name: name.into(),
        conclusion: conclusion.into(),
    }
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
            by: "carl".into(),
            body: "Nice. ".into(),
        }],
        reviews: vec![
            verdict("bob", "APPROVED", ""),
            verdict("dan", "CHANGES_REQUESTED", "Add a test."),
        ],
        checks: vec![check("build", "FAILURE"), check("lint", "SUCCESS")],
    };
    let mut reads = MockGitHost::new();
    reads
        .expect_detail()
        .withf(|repo, n| repo.repo.as_str() == "acme/orders" && *n == prw_types::PrNumber::new(167))
        .returning(move |_, _| Ok(detail.clone()));
    reads.expect_diff().returning(|_, _| Ok("+a\n".into()));
    reads.expect_line_comments().returning(|_, _| {
        Ok(vec![LineComment {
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
        text.pr("167").expect("the text"),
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
