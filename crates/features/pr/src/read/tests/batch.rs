use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::Keyed;
use prw_core::HostError;
use prw_types::PrNumber;
use serde_json::{json, Value};
use testkit::Whole;

use super::Got;

fn node(number: u64) -> Value {
    let mut node = Whole::pr();
    node["number"] = json!(number);
    node
}

fn whole(number: u64) -> Keyed<PrNumber, RemotePr> {
    Keyed {
        key: PrNumber::new(number),
        result: Ok(Some(RemotePr::read(&node(number)).expect("a whole node"))),
    }
}

fn pulled(prs: Vec<Keyed<PrNumber, RemotePr>>) -> (usize, Vec<u64>) {
    let mut got = Got::default();
    let mut pictures = 0;
    for pr in prs {
        if got.pull(pr).is_some() {
            pictures += 1;
        }
    }
    let cut = got.cut.iter().map(|(number, _)| number.get()).collect();
    (pictures, cut)
}

#[test]
fn a_batch_with_no_pr_key_is_cut_not_gone() {
    let missing = Keyed {
        key: PrNumber::new(7),
        result: Err(HostError::Garbled {
            what: String::new(),
            why: serde_json::from_str::<u8>("").expect_err("no pr7 key"),
        }),
    };
    let (_, cut) = pulled(vec![missing, whole(8)]);
    assert_eq!(cut, [7]);
}

#[test]
fn a_null_pr_is_skipped() {
    let gone = Keyed {
        key: PrNumber::new(7),
        result: Ok(None),
    };
    let (pictures, cut) = pulled(vec![gone, whole(8)]);
    assert_eq!(cut, Vec::<u64>::new());
    assert_eq!(pictures, 1);
}

mod read {
    use std::time::Duration;

    use prw_core::githost::remotepr::RemotePr;
    use prw_core::githost::{Compared, Keyed, MockGitHost, PrBatch, Wrote};
    use prw_core::HostError;
    use prw_types::settings;
    use prw_types::PrNumber;
    use serde_json::{json, Value};

    use super::super::Repo;
    use super::node;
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

    fn batch(nodes: &[Value]) -> PrBatch {
        PrBatch {
            main: "main".into(),
            main_sha: None,
            prs: nodes
                .iter()
                .map(|node| Keyed {
                    key: PrNumber::new(node["number"].as_u64().unwrap()),
                    result: Ok(Some(RemotePr::read(node).expect("a whole node"))),
                })
                .collect(),
        }
    }

    fn seven(merged: bool) -> Value {
        let mut node = node(7);
        node["merged"] = json!(merged);
        node["comments"]["nodes"][0]["body"] = json!("<!-- pr-watch:rebase -->\nRebased on main.");
        node["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"][1]
            ["state"] = json!("FAILURE");
        node
    }

    fn host(seven: Value) -> MockGitHost {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .returning(|_, _| Ok(vec![PrNumber::new(7)]));
        host.expect_prs()
            .returning(move |_, _, _| Ok(batch(std::slice::from_ref(&seven))));
        host.expect_branch_tips()
            .withf(|repo, names, _| repo.repo.as_str() == "acme/orders" && names == ["main"])
            .returning(|_, names, _| {
                Ok(vec![Keyed {
                    key: names[0].clone(),
                    result: Ok(Some("aaaa1111234".parse().unwrap())),
                }])
            });
        host.expect_behind()
            .withf(|_, tip, _, _| tip == "aaaa1111234")
            .returning(|_, _, _, _| {
                Ok(Compared {
                    behind: 3,
                    base: "abcdef1234".parse().unwrap(),
                })
            });
        host
    }

    #[test]
    fn the_open_prs_and_the_known_ones_are_read_in_one_batch_within_the_limit() {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .withf(|repo, left| repo.repo.as_str() == "acme/orders" && *left <= LIMIT)
            .returning(|_, _| Ok(vec![PrNumber::new(7)]));
        host.expect_prs()
            .withf(|_, numbers, left| {
                numbers == [PrNumber::new(7), PrNumber::new(8)] && *left <= LIMIT
            })
            .returning(|_, _, _| Ok(batch(&[node(7), node(8)])));
        let repo = orders("ann");
        let (timed, got) = Repo::new(&host, &repo, LIMIT).read(&[PrNumber::new(8)]);
        let got = got.expect("the read");
        let keys: Vec<&str> = got.pictures.iter().map(|one| one.key.as_str()).collect();
        assert_eq!(keys, ["orders#7", "orders#8"]);
        assert!(got.pictures.iter().all(|one| one.main == "main"));
        let calls: Vec<&str> = timed.calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(calls, ["open PRs", "PRs 1–2"]);
    }

    #[test]
    fn a_read_past_its_limit_is_timed_out_with_the_limit_named() {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .returning(|_, _| Err(HostError::TimedOut));
        let repo = orders("ann");
        let (_, got) = Repo::new(&host, &repo, Duration::ZERO).read(&[]);
        let timed_out = Error::TimedOut {
            repo: "orders".into(),
            limit: "0 min".into(),
        };
        assert_eq!(
            got.err().map(|why| why.to_string()),
            Some(timed_out.to_string())
        );
    }

    #[test]
    fn a_timeout_before_the_repo_limit_reports_the_real_reason() {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .returning(|_, _| Err(HostError::TimedOut));
        let repo = orders("ann");
        let (_, got) = Repo::new(&host, &repo, LIMIT).read(&[]);
        let failed = Error::Failed {
            repo: "orders".into(),
            why: "GitHub did not answer in time".into(),
        };
        assert_eq!(
            got.err().map(|why| why.to_string()),
            Some(failed.to_string())
        );
    }

    #[test]
    fn a_read_github_refuses_fails_with_its_words() {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .returning(|_, _| Err(HostError::Said("HTTP 502".into())));
        let repo = orders("ann");
        let (_, got) = Repo::new(&host, &repo, LIMIT).read(&[]);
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
        let got = Repo::new(&host(seven(false)), &repo, LIMIT)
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
        let mut host = host(seven(true));
        host.expect_minimize()
            .withf(|repo, node| repo.repo.as_str() == "acme/orders" && node == "C1")
            .times(1)
            .returning(|_, _| Wrote::Done(String::new()));
        let repo = orders("me");
        let got = Repo::new(&host, &repo, LIMIT)
            .read(&[])
            .1
            .expect("the read");
        assert_eq!(got.pictures[0].hide_refused, Vec::<String>::new());
    }

    #[test]
    fn main_sha_from_batch_skips_branch_tips_for_default_branch() {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .returning(|_, _| Ok(vec![PrNumber::new(7)]));
        host.expect_prs().returning(|_, _, _| {
            let mut b = batch(&[seven(false)]);
            b.main_sha = Some("aaaa1111234".parse().unwrap());
            Ok(b)
        });
        host.expect_branch_tips().times(0);
        host.expect_behind()
            .withf(|_, tip, _, _| tip == "aaaa1111234")
            .times(1)
            .returning(|_, _, _, _| {
                Ok(Compared {
                    behind: 3,
                    base: "abcdef1234".parse().unwrap(),
                })
            });

        let repo = orders("me");
        let got = Repo::new(&host, &repo, LIMIT)
            .read(&[])
            .1
            .expect("the read");
        assert_eq!(
            got.main_sha.as_ref().map(|sha| sha.as_str()),
            Some("aaaa1111234")
        );
        assert_eq!(
            got.pictures[0]
                .tip
                .as_ref()
                .map(prw_types::CommitSha::as_str),
            Some("aaaa111")
        );
    }
}

mod big {
    use std::time::Duration;

    use prw_core::githost::remotepr::RemotePr;
    use prw_core::githost::{Keyed, MockGitHost, PrBatch};
    use prw_types::settings;
    use prw_types::PrNumber;

    use super::node;

    fn all(numbers: &[PrNumber]) -> PrBatch {
        PrBatch {
            main: "main".into(),
            main_sha: None,
            prs: numbers
                .iter()
                .map(|number| Keyed {
                    key: *number,
                    result: Ok(Some(
                        RemotePr::read(&node(number.get())).expect("a whole node"),
                    )),
                })
                .collect(),
        }
    }

    #[test]
    fn twelve_open_prs_are_read_in_two_batches_and_nothing_is_written() {
        let mut host = MockGitHost::new();
        host.expect_open_numbers()
            .returning(|_, _| Ok((1..=12).map(PrNumber::new).collect()));
        host.expect_prs()
            .returning(|_, numbers, _| Ok(all(numbers)));
        let repo = settings::Repo {
            repo: "acme/big".parse().unwrap(),
            name: "big".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
        };
        let limit = Duration::from_mins(4);
        let (timed, got) = super::super::Repo::new(&host, &repo, limit).read(&[]);
        let calls: Vec<&str> = timed.calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(calls, ["open PRs", "PRs 1–10", "PRs 11–12"]);
        assert_eq!(got.expect("the read").pictures.len(), 12);
    }
}
