use prw_core::prreads::MockPrReads;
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

fn long_diff() -> MockPrReads {
    let mut reads = MockPrReads::new();
    reads.expect_diff().returning(|_, _| {
        Ok((1..=728).fold(String::new(), |mut out, n| {
            let _ = writeln!(out, "+line {n}");
            out
        }))
    });
    reads
}

fn diff_from(from: &str) -> Result<String, (u8, String)> {
    let (repo, reads) = (orders(), long_diff());
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
    };
    text.diff("190", from).map_err(|why| (why.code, why.line))
}

#[test]
fn a_long_diff_is_cut_with_the_word_that_reads_the_rest() {
    let first = diff_from("1").expect("the first page");
    assert!(first.ends_with(
        "+line 400\n[cut at 400 of 728 lines; read the rest with `prw read pr orders 190 diff 401`]\n"
    ), "{first}");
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
    let (repo, mut reads) = (orders(), MockPrReads::new());
    reads
        .expect_job_log()
        .returning(|_, _| Ok("one\n\x1b[31mtwo\x1b[0m\nthree\n".into()));
    let text = PrText {
        name: "orders",
        repo: &repo,
        reads: &reads,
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
