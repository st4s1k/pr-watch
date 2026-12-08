use proptest::prelude::*;
use serde_json::{json, Value};
use testkit::Whole;

use super::Got;
use crate::answer::Batch;
use crate::picture::Picture;
use crate::read::node::Node;

const NUMBERS: [u64; 2] = [7, 8];

fn answer() -> Value {
    let node = |number: u64| {
        let mut node: Value = serde_json::from_str(include_str!("node.json")).expect("the node");
        node["number"] = json!(number);
        node
    };
    json!({"data": {"repository": {
        "defaultBranchRef": {"name": "main"},
        "pr7": node(7),
        "pr8": node(8),
    }}})
}

struct Read {
    main: String,
    pictures: Vec<(u64, Picture)>,
    cut: Vec<u64>,
}

fn read(text: &str) -> Option<Read> {
    let batch = Batch::read(text).ok()?;
    let mut got = Got::default();
    let mut pictures = Vec::new();
    for number in NUMBERS {
        let pr = prw_types::PrNumber::new(number);
        if let Some(pull) = got.pull(pr, batch.node(pr)) {
            let picture = Node::of("acme/orders", "me", &pull).picture().0;
            pictures.push((number, picture));
        }
    }
    Some(Read {
        main: batch.main().into(),
        pictures,
        cut: got.cut.iter().map(|(number, _)| number.get()).collect(),
    })
}

fn whole() -> Whole {
    Whole::of(answer())
}

proptest! {
    #[test]
    fn broken_batches_are_an_error_or_cut_or_the_whole_read(text in whole().broken()) {
        let truth = read(whole().text()).expect("the whole batch");
        if let Some(read) = read(&text) {
            prop_assert_eq!(&read.main, &truth.main, "{}", text);
            for (number, picture) in &truth.pictures {
                let same = read.pictures.iter().any(|(at, one)| at == number && one == picture);
                prop_assert!(read.cut.contains(number) || same, "PR {} from {}", number, text);
            }
        }
    }
}

#[test]
fn a_batch_with_no_pr_key_is_cut_not_gone() {
    let mut cut = answer();
    cut["data"]["repository"]
        .as_object_mut()
        .expect("the repository")
        .remove("pr7");
    let read = read(&cut.to_string()).expect("a batch");
    assert_eq!(read.cut, [7]);
}

#[test]
fn a_batch_with_no_default_branch_key_is_an_error() {
    let mut cut = answer();
    cut["data"]["repository"]
        .as_object_mut()
        .expect("the repository")
        .remove("defaultBranchRef");
    assert!(Batch::read(&cut.to_string()).is_err());
}

#[test]
fn a_null_pr_is_skipped() {
    let mut gone = answer();
    gone["data"]["repository"]["pr7"] = Value::Null;
    let read = read(&gone.to_string()).expect("a batch");
    assert_eq!(read.cut, Vec::<u64>::new());
    assert_eq!(read.pictures.len(), 1);
}

mod read {
    use std::time::Duration;

    use prw_core::githost::Wrote;
    use prw_core::process::Failed;
    use prw_core::prreads::MockPrReads;
    use prw_core::prwrites::MockPrWrites;
    use prw_types::settings;
    use serde_json::{json, Value};

    use super::super::Repo;
    use super::answer;
    use crate::Error;

    const LIMIT: Duration = Duration::from_mins(4);

    fn orders(me: &str) -> settings::Repo {
        settings::Repo {
            repo: "acme/orders".parse().unwrap(),
            name: "orders".parse().unwrap(),
            host: String::new(),
            me: (!me.is_empty()).then(|| me.parse().unwrap()),
            folder: String::new(),
        }
    }

    fn seven(merged: bool) -> String {
        let mut node: Value = serde_json::from_str(include_str!("node.json")).expect("the node");
        node["number"] = json!(7);
        node["merged"] = json!(merged);
        node["comments"]["nodes"][0]["body"] = json!("<!-- pr-watch:rebase -->\nRebased on main.");
        node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"][1]
            ["state"] = json!("FAILURE");
        json!({"data": {"repository": {"defaultBranchRef": {"name": "main"}, "pr7": node}}})
            .to_string()
    }

    fn reads(batch: String) -> MockPrReads {
        let mut reads = MockPrReads::new();
        reads
            .expect_open_numbers()
            .returning(|_, _| Ok("7\n".into()));
        reads
            .expect_pr_batch()
            .returning(move |_, _, _| Ok(batch.clone()));
        reads
            .expect_branch_tip()
            .withf(|repo, branch, _| repo.repo.as_str() == "acme/orders" && branch == "main")
            .returning(|_, _, _| Ok(r#"{"sha":"aaaa1111234"}"#.into()));
        reads
            .expect_compare_heads()
            .withf(|_, tip, _, _| tip == "aaaa1111234")
            .returning(|_, _, _, _| Ok(r#"{"behind":3,"base":"abcdef1234"}"#.into()));
        reads
    }

    #[test]
    fn the_open_prs_and_the_known_ones_are_read_in_one_batch_within_the_limit() {
        let mut reads = MockPrReads::new();
        reads
            .expect_open_numbers()
            .withf(|repo, left| repo.repo.as_str() == "acme/orders" && *left <= LIMIT)
            .returning(|_, _| Ok("7\n".into()));
        reads
            .expect_pr_batch()
            .withf(|_, query, left| {
                query.contains("pr7:") && query.contains("pr8:") && *left <= LIMIT
            })
            .returning(|_, _, _| Ok(answer().to_string()));
        let repo = orders("ann");
        let (timed, got) = Repo::new(&reads, &MockPrWrites::new(), &repo, LIMIT)
            .read(&[prw_types::PrNumber::new(8)]);
        let got = got.expect("the read");
        let keys: Vec<&str> = got.pictures.iter().map(|one| one.key.as_str()).collect();
        assert_eq!(keys, ["orders#7", "orders#8"]);
        assert!(got.pictures.iter().all(|one| one.main == "main"));
        let calls: Vec<&str> = timed.calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(calls, ["open PRs", "PRs 1–2"]);
    }

    #[test]
    fn a_read_past_its_limit_is_timed_out_with_the_limit_named() {
        let mut reads = MockPrReads::new();
        reads
            .expect_open_numbers()
            .returning(|_, _| Err(Failed::TimedOut));
        let repo = orders("ann");
        let (_, got) = Repo::new(&reads, &MockPrWrites::new(), &repo, LIMIT).read(&[]);
        let timed_out = Error::TimedOut {
            repo: "orders".into(),
            limit: "4 min".into(),
        };
        assert_eq!(
            got.err().map(|why| why.to_string()),
            Some(timed_out.to_string())
        );
    }

    #[test]
    fn a_read_github_refuses_fails_with_its_words() {
        let mut reads = MockPrReads::new();
        reads
            .expect_open_numbers()
            .returning(|_, _| Err(Failed::Said("HTTP 502".into())));
        let repo = orders("ann");
        let (_, got) = Repo::new(&reads, &MockPrWrites::new(), &repo, LIMIT).read(&[]);
        let failed = Error::Failed {
            repo: "orders".into(),
            why: "HTTP 502".into(),
        };
        assert_eq!(
            got.err().map(|why| why.to_string()),
            Some(failed.to_string())
        );
    }

    #[test]
    fn an_open_pr_of_yours_with_a_red_stale_main_reads_its_base_tip_and_how_far_behind_it_is() {
        let repo = orders("me");
        let got = Repo::new(&reads(seven(false)), &MockPrWrites::new(), &repo, LIMIT)
            .read(&[])
            .1
            .expect("the read");
        let picture = &got.pictures[0];
        assert_eq!(
            (
                picture.tip.as_ref().map(prw_types::CommitSha::as_str),
                picture.behind_by,
                picture.forked.as_ref().map(prw_types::CommitSha::as_str)
            ),
            (Some("aaaa111"), 3, Some("abcdef1"))
        );
    }

    #[test]
    fn a_merged_pr_of_yours_has_its_old_note_hidden_once() {
        let mut writes = MockPrWrites::new();
        writes
            .expect_minimize()
            .withf(|repo, node| repo.repo.as_str() == "acme/orders" && node == "C1")
            .times(1)
            .returning(|_, _| Wrote::Done(String::new()));
        let repo = orders("me");
        let got = Repo::new(&reads(seven(true)), &writes, &repo, LIMIT)
            .read(&[])
            .1
            .expect("the read");
        assert_eq!(got.pictures[0].hide_refused, Vec::<String>::new());
    }
}

mod big {
    use std::time::Duration;

    use prw_core::prreads::MockPrReads;
    use prw_core::prwrites::MockPrWrites;
    use prw_types::settings;
    use serde_json::{json, Map, Value};

    use super::super::Repo;

    fn all(numbers: impl Iterator<Item = u64>) -> String {
        let mut repository = Map::new();
        repository.insert("defaultBranchRef".into(), json!({"name": "main"}));
        for number in numbers {
            let mut node: Value =
                serde_json::from_str(include_str!("node.json")).expect("the node");
            node["number"] = json!(number);
            repository.insert(format!("pr{number}"), node);
        }
        json!({"data": {"repository": repository}}).to_string()
    }

    #[test]
    fn twelve_open_prs_are_read_in_two_batches_and_nothing_is_written() {
        let mut reads = MockPrReads::new();
        let listed = (1..=12)
            .map(|number: u64| number.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        reads
            .expect_open_numbers()
            .returning(move |_, _| Ok(listed.clone()));
        reads.expect_pr_batch().returning(|_, _, _| Ok(all(1..=12)));
        let repo = settings::Repo {
            repo: "acme/big".parse().unwrap(),
            name: "big".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
        };
        let limit = Duration::from_mins(4);
        let (timed, got) = Repo::new(&reads, &MockPrWrites::new(), &repo, limit).read(&[]);
        let calls: Vec<&str> = timed.calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(calls, ["open PRs", "PRs 1–10", "PRs 11–12"]);
        assert_eq!(got.expect("the read").pictures.len(), 12);
    }
}
