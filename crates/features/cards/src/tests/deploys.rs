use prw_core::branches::MockBranches;
use prw_core::environment::Environment;
use prw_core::githost::Compared;
use prw_core::prreads::MockPrReads;
use prw_core::HostError;
use prw_types::reponame::RepoName;
use prw_types::settings::Repo;
use serde_json::Value;

use super::{Deploys, Shown};

fn repo() -> Repo {
    Repo {
        repo: "acme/shop".parse().unwrap(),
        name: "shop".parse().unwrap(),
        host: "github.com".into(),
        me: "me".parse().ok(),
        folder: String::new(),
    }
}

fn env(name: &str) -> Environment {
    Environment {
        name: name.into(),
        repo: "acme/deploys".into(),
        file: format!("shop/{name}.yaml"),
        pattern: r"tag: (\S+)".into(),
    }
}

fn shown(number: u64, merge: &str) -> Shown {
    Shown {
        key: format!("shop#{number}"),
        repo: repo(),
        merge: merge.into(),
    }
}

fn two(_: &RepoName) -> Vec<Environment> {
    vec![env("dev"), env("stage")]
}

fn none(_: &RepoName) -> Vec<Environment> {
    vec![]
}

fn files(branches: &mut MockBranches, tags: &'static [(&'static str, &'static str)]) {
    branches
        .expect_file_since()
        .returning(move |_, _, path, _| {
            let found = tags.iter().find(|(name, _)| path.contains(name));
            match found {
                Some((_, tag)) => Ok((Some("e1".into()), format!("image:\n  tag: {tag}\n"))),
                None => Err(HostError::Said("HTTP 404".into())),
            }
        });
}

fn compares(reads: &mut MockPrReads, behind: &'static [(&'static str, u32)]) {
    reads.expect_behind().returning(move |_, _, head, _| {
        match behind.iter().find(|(tag, _)| *tag == head) {
            Some((_, behind)) => Ok(Compared {
                behind: *behind,
                base: "abcdef1".parse().unwrap(),
            }),
            None => Err(HostError::Said("no such revision".into())),
        }
    });
}

fn states(deploys: &Deploys, key: &str) -> Vec<(String, String)> {
    deploys
        .chips(key)
        .as_array()
        .unwrap()
        .iter()
        .map(|chip| {
            (
                chip["name"].as_str().unwrap().to_string(),
                chip["state"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn two_environments_show_deployed_and_older() {
    let mut branches = MockBranches::new();
    files(&mut branches, &[("dev", "v9"), ("stage", "v3")]);
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v9", 0), ("v3", 2)]);
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(7, "m7")], &two, &reads, &branches);
    assert_eq!(
        states(&deploys, "shop#7"),
        pairs(&[("dev", "yes"), ("stage", "no")])
    );
}

#[test]
fn an_unread_file_or_unknown_revision_shows_unknown_with_why() {
    let mut branches = MockBranches::new();
    files(&mut branches, &[("stage", "v-gone"), ("prod", "v9")]);
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v9", 0)]);
    let three = |_: &RepoName| vec![env("dev"), env("stage"), env("prod")];
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(7, "m7")], &three, &reads, &branches);
    assert_eq!(
        states(&deploys, "shop#7"),
        pairs(&[("dev", "unknown"), ("stage", "unknown"), ("prod", "yes")])
    );
    let chips = deploys.chips("shop#7");
    let why = |at: usize| chips[at]["why"].as_str().unwrap().to_string();
    assert!(why(0).contains("shop/dev.yaml not read"), "{}", why(0));
    assert!(
        why(1).contains("v-gone not found in acme/shop"),
        "{}",
        why(1)
    );
}

#[test]
fn a_repo_without_environments_reads_nothing() {
    let branches = MockBranches::new();
    let reads = MockPrReads::new();
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(7, "m7")], &none, &reads, &branches);
    assert_eq!(deploys.chips("shop#7"), serde_json::json!([]));
}

#[test]
fn a_moved_revision_turns_deployed_at_the_next_refresh() {
    let one = |_: &RepoName| vec![env("dev")];
    let mut branches = MockBranches::new();
    files(&mut branches, &[("dev", "v1")]);
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v1", 4)]);
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(7, "m7")], &one, &reads, &branches);
    assert_eq!(states(&deploys, "shop#7"), pairs(&[("dev", "no")]));

    let mut branches = MockBranches::new();
    files(&mut branches, &[("dev", "v2")]);
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v2", 0)]);
    deploys.refresh(&[shown(7, "m7")], &one, &reads, &branches);
    assert_eq!(states(&deploys, "shop#7"), pairs(&[("dev", "yes")]));
}

#[test]
fn a_pr_gone_from_the_page_reads_nothing_and_drops_its_chips() {
    let one = |_: &RepoName| vec![env("dev")];
    let mut branches = MockBranches::new();
    files(&mut branches, &[("dev", "v1")]);
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v1", 0)]);
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(7, "m7")], &one, &reads, &branches);

    let silent_branches = MockBranches::new();
    let silent_reads = MockPrReads::new();
    deploys.refresh(&[], &one, &silent_reads, &silent_branches);
    assert_eq!(deploys.chips("shop#7"), serde_json::json!([]));
}

#[test]
fn an_earlier_merge_is_deployed_when_the_later_one_is() {
    let one = |_: &RepoName| vec![env("dev")];
    let mut branches = MockBranches::new();
    branches
        .expect_file_since()
        .times(1)
        .returning(|_, _, _, _| Ok((Some("e1".into()), "tag: v5\n".into())));
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v5", 0)]);
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(8, "m8"), shown(7, "m7")], &one, &reads, &branches);
    assert_eq!(states(&deploys, "shop#8"), pairs(&[("dev", "yes")]));
    assert_eq!(states(&deploys, "shop#7"), pairs(&[("dev", "yes")]));
}

#[test]
fn an_unchanged_file_reuses_the_verdict() {
    let one = |_: &RepoName| vec![env("dev")];
    let mut branches = MockBranches::new();
    files(&mut branches, &[("dev", "v1")]);
    let mut reads = MockPrReads::new();
    compares(&mut reads, &[("v1", 0)]);
    let mut deploys = Deploys(Value::Null);
    deploys.refresh(&[shown(7, "m7")], &one, &reads, &branches);

    let mut branches = MockBranches::new();
    branches
        .expect_file_since()
        .withf(|_, _, _, etag| etag.as_deref() == Some("e1"))
        .returning(|_, _, _, _| Err(HostError::NotModified("HTTP 304".into())));
    let reads = MockPrReads::new();
    deploys.refresh(&[shown(7, "m7")], &one, &reads, &branches);
    assert_eq!(states(&deploys, "shop#7"), pairs(&[("dev", "yes")]));
}
