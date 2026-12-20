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
        host.expect_repo_document().returning(|_, _, _, _| {
            Ok(prw_core::githost::RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: PrBatch::default(),
                branches: Vec::new(),
                ..Default::default()
            })
        });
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
        host.expect_repo_document()
            .withf(|repo, numbers, _, left| {
                repo.repo.as_str() == "acme/orders"
                    && numbers == [PrNumber::new(8)]
                    && *left <= LIMIT
            })
            .returning(|_, _, _, _| {
                Ok(prw_core::githost::RepoDocument {
                    open: vec![PrNumber::new(7)],
                    batch: batch(&[node(8)]),
                    branches: Vec::new(),
                    ..Default::default()
                })
            });
        host.expect_prs()
            .withf(|_, numbers, left| numbers == [PrNumber::new(7)] && *left <= LIMIT)
            .returning(|_, _, _| Ok(batch(&[node(7)])));
        let repo = orders("ann");
        let (timed, got) = Repo::new(&host, &repo, LIMIT).read(&[PrNumber::new(8)]);
        let got = got.expect("the read");
        let keys: Vec<&str> = got.pictures.iter().map(|one| one.key.as_str()).collect();
        assert_eq!(keys, ["orders#8", "orders#7"]);
        assert!(got.pictures.iter().all(|one| one.main == "main"));
        let calls: Vec<&str> = timed.calls.iter().map(|call| call.name.as_str()).collect();
        assert_eq!(calls, ["open PRs", "PRs 2–2"]);
    }

    #[test]
    fn a_read_past_its_limit_is_timed_out_with_the_limit_named() {
        let mut host = MockGitHost::new();
        host.expect_repo_document()
            .returning(|_, _, _, _| Err(HostError::TimedOut));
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
        host.expect_repo_document()
            .returning(|_, _, _, _| Err(HostError::TimedOut));
        let repo = orders("ann");
        let (_, got) = Repo::new(&host, &repo, LIMIT).read(&[]);
        let failed = Error::Failed {
            repo: "orders".into(),
            why: "GitHub did not answer in time".into(),
            reach: prw_core::reach::Reach::Lost,
            network: true,
        };
        assert_eq!(
            got.err().map(|why| why.to_string()),
            Some(failed.to_string())
        );
    }

    #[test]
    fn a_read_github_refuses_fails_with_its_words() {
        let mut host = MockGitHost::new();
        host.expect_repo_document()
            .returning(|_, _, _, _| Err(HostError::Said("HTTP 502".into())));
        let repo = orders("ann");
        let (_, got) = Repo::new(&host, &repo, LIMIT).read(&[]);
        let failed = Error::Failed {
            repo: "orders".into(),
            why: "HTTP 502".into(),
            reach: prw_core::reach::Reach::Turned,
            network: false,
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
        host.expect_repo_document().returning(|_, _, _, _| {
            Ok(prw_core::githost::RepoDocument {
                open: vec![PrNumber::new(7)],
                batch: PrBatch {
                    main: "main".into(),
                    main_sha: Some("aaaa1111234".parse().unwrap()),
                    prs: Vec::new(),
                },
                branches: Vec::new(),
                ..Default::default()
            })
        });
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
            got.main_sha.as_ref().map(prw_types::CommitSha::as_str),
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
        host.expect_repo_document().returning(|_, _, _, _| {
            Ok(prw_core::githost::RepoDocument {
                open: (1..=12).map(PrNumber::new).collect(),
                batch: PrBatch::default(),
                branches: Vec::new(),
                ..Default::default()
            })
        });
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

    type DocFn = Box<
        dyn Fn(
                &settings::Repo,
                &[PrNumber],
            ) -> Result<prw_core::githost::RepoDocument, prw_core::HostError>
            + Send
            + Sync,
    >;
    type PrsFn = Box<
        dyn Fn(&settings::Repo, &[PrNumber]) -> Result<PrBatch, prw_core::HostError> + Send + Sync,
    >;

    struct FakeHost {
        doc: DocFn,
        prs: PrsFn,
    }

    impl prw_core::githost::GitHost for FakeHost {
        fn commits(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<Vec<prw_core::githost::CommitAuthor>, prw_core::HostError> {
            unreachable!()
        }
        fn facts(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<prw_core::githost::Facts, prw_core::HostError> {
            unreachable!()
        }
        fn standing(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
        ) -> Result<prw_core::githost::Standing, prw_core::HostError> {
            unreachable!()
        }
        fn review_off(&self, _: &settings::Repo, _: PrNumber, _: &str) -> bool {
            unreachable!()
        }
        fn compare(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &prw_types::CommitSha,
            _: &prw_types::CommitSha,
        ) -> Result<String, prw_core::HostError> {
            unreachable!()
        }
        fn state(&self, _: &settings::Repo, _: PrNumber) -> prw_core::githost::PrState {
            unreachable!()
        }
        fn threads(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<Vec<prw_core::githost::Thread>, prw_core::HostError> {
            unreachable!()
        }
        fn diff(&self, _: &settings::Repo, _: PrNumber) -> Result<String, prw_core::HostError> {
            unreachable!()
        }
        fn files(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<Vec<String>, prw_core::HostError> {
            unreachable!()
        }
        fn thread_starter(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Option<prw_types::GitLogin>, prw_core::HostError> {
            unreachable!()
        }
        fn comment_author(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Option<prw_types::GitLogin>, prw_core::HostError> {
            unreachable!()
        }
        fn job_log(&self, _: &settings::Repo, _: &str) -> Result<String, prw_core::HostError> {
            unreachable!()
        }
        fn failed_runs(
            &self,
            _: &settings::Repo,
            _: &prw_types::CommitSha,
        ) -> Result<Vec<String>, prw_core::HostError> {
            unreachable!()
        }
        fn merged_reviews(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Vec<prw_core::githost::MergedReview>, prw_core::HostError> {
            unreachable!()
        }
        fn failed_checks(&self, _: &settings::Repo, _: &str) -> Result<u64, prw_core::HostError> {
            unreachable!()
        }
        fn my_teams(&self, _: &settings::Repo) -> Result<Vec<String>, prw_core::HostError> {
            Ok(Vec::new())
        }
        fn open_numbers(
            &self,
            _: &settings::Repo,
            _: Duration,
        ) -> Result<Vec<PrNumber>, prw_core::HostError> {
            unreachable!()
        }
        fn repo_document(
            &self,
            repo: &settings::Repo,
            numbers: &[PrNumber],
            _: &[prw_types::TicketKey],
            _: Duration,
        ) -> Result<prw_core::githost::RepoDocument, prw_core::HostError> {
            (self.doc)(repo, numbers)
        }
        fn repo_probe(
            &self,
            _: &settings::Repo,
            _: &[PrNumber],
            _: &[PrNumber],
            _: Duration,
        ) -> Result<prw_core::githost::RepoProbe, prw_core::HostError> {
            unreachable!()
        }
        fn prs(
            &self,
            repo: &settings::Repo,
            numbers: &[PrNumber],
            _: Duration,
        ) -> Result<PrBatch, prw_core::HostError> {
            (self.prs)(repo, numbers)
        }
        fn branch_tips(
            &self,
            _: &settings::Repo,
            _: &[String],
            _: Duration,
        ) -> Result<Vec<Keyed<String, prw_types::CommitSha>>, prw_core::HostError> {
            unreachable!()
        }
        fn behind(
            &self,
            _: &settings::Repo,
            _: &str,
            _: &str,
            _: Duration,
        ) -> Result<prw_core::githost::Compared, prw_core::HostError> {
            unreachable!()
        }
        fn talk(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<prw_core::githost::remotepr::Talk, prw_core::HostError> {
            unreachable!()
        }
        fn reviews(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<Vec<prw_core::githost::HostReview>, prw_core::HostError> {
            unreachable!()
        }
        fn conversation(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<Vec<prw_core::githost::HostComment>, prw_core::HostError> {
            unreachable!()
        }
        fn line_comments(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<Vec<prw_core::githost::LineComment>, prw_core::HostError> {
            unreachable!()
        }
        fn posted(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<prw_core::githost::Posted, prw_core::HostError> {
            unreachable!()
        }
        fn summary(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<prw_core::githost::Summary, prw_core::HostError> {
            unreachable!()
        }
        fn detail(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<prw_core::githost::Detail, prw_core::HostError> {
            unreachable!()
        }
        fn thread_talk(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Option<prw_core::githost::ThreadTalk>, prw_core::HostError> {
            unreachable!()
        }
        fn check_runs(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Vec<prw_core::githost::CheckRun>, prw_core::HostError> {
            unreachable!()
        }
        fn open_prs(
            &self,
            _: &settings::Repo,
        ) -> Result<Vec<prw_core::githost::OpenPr>, prw_core::HostError> {
            unreachable!()
        }
        fn search_prs(
            &self,
            _: &settings::Repo,
            _: &str,
            _: Option<String>,
        ) -> Result<Vec<prw_core::githost::OpenPr>, prw_core::HostError> {
            unreachable!()
        }
        fn workflow_runs(
            &self,
            _: &settings::Repo,
            _: &prw_core::githost::RunFilter,
        ) -> Result<Vec<prw_core::githost::WorkflowRun>, prw_core::HostError> {
            unreachable!()
        }
        fn run_jobs(
            &self,
            _: &settings::Repo,
            _: &str,
            _: Option<u32>,
        ) -> Result<Vec<prw_core::githost::RunJob>, prw_core::HostError> {
            unreachable!()
        }
        fn repo_comments(
            &self,
            _: &settings::Repo,
            _: u32,
        ) -> Result<Vec<prw_core::githost::LineComment>, prw_core::HostError> {
            unreachable!()
        }
        fn visible(
            &self,
            _: &str,
        ) -> Result<Vec<prw_core::githost::VisibleRepo>, prw_core::HostError> {
            unreachable!()
        }
        fn my_ended(
            &self,
            _: &str,
            _: Option<String>,
        ) -> Result<Vec<prw_core::githost::EndedPr>, prw_core::HostError> {
            unreachable!()
        }
        fn note(&self, _: &settings::Repo, _: PrNumber, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn comment(&self, _: &settings::Repo, _: PrNumber, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn comment_once(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn reply(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
            _: &str,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn edit(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &prw_core::githost::Edit,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn set_base(&self, _: &settings::Repo, _: PrNumber, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn approve(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &prw_types::CommitSha,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn review(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: prw_core::githost::ReviewEvent,
            _: &prw_types::CommitSha,
            _: &str,
            _: &[prw_core::githost::Inline],
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn edit_review(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
            _: &str,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn dismiss(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
            _: &str,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn hide_review(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn fold_notes_after_merge(
            &self,
            _: &settings::Repo,
            _: PrNumber,
        ) -> Result<(), prw_core::HostError> {
            unreachable!()
        }
        fn fold_old_reviews(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &str,
        ) -> Result<(), prw_core::HostError> {
            unreachable!()
        }
        fn ready(&self, _: &settings::Repo, _: PrNumber) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn merge(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: prw_core::githost::MergeMethod,
            _: &prw_types::CommitSha,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn request_reviewers(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &[prw_types::GitLogin],
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn remove_reviewers(
            &self,
            _: &settings::Repo,
            _: PrNumber,
            _: &[prw_types::GitLogin],
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn minimize(&self, _: &settings::Repo, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn delete_comment(&self, _: &settings::Repo, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn edit_comment(&self, _: &settings::Repo, _: &str, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn edit_inline(&self, _: &settings::Repo, _: &str, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn resolve(&self, _: &settings::Repo, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn rerun_failed(&self, _: &settings::Repo, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn branches_named(
            &self,
            _: &settings::Repo,
            _: &prw_types::TicketKey,
        ) -> Result<Vec<String>, prw_core::HostError> {
            unreachable!()
        }
        fn branches(
            &self,
            _: &settings::Repo,
            _: &[prw_types::TicketKey],
        ) -> Result<Vec<String>, prw_core::HostError> {
            unreachable!()
        }
        fn branches_within(
            &self,
            _: &settings::Repo,
            _: &[prw_types::TicketKey],
            _: Duration,
        ) -> Result<Vec<String>, prw_core::HostError> {
            unreachable!()
        }
        fn open_prs_on(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Vec<String>, prw_core::HostError> {
            unreachable!()
        }
        fn open_pr_on(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Option<String>, prw_core::HostError> {
            unreachable!()
        }
        fn base_merged(&self, _: &settings::Repo, _: &str) -> Result<bool, prw_core::HostError> {
            unreachable!()
        }
        fn delete_branch(&self, _: &settings::Repo, _: &str) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn create_pr(
            &self,
            _: &settings::Repo,
            _: &str,
            _: &str,
            _: &str,
            _: &std::path::Path,
            _: bool,
        ) -> prw_core::githost::Wrote {
            unreachable!()
        }
        fn merged_under(
            &self,
            _: &settings::Repo,
            _: &str,
            _: &str,
        ) -> Result<Option<(PrNumber, prw_types::CommitSha)>, prw_core::HostError> {
            unreachable!()
        }
        fn merged_into(
            &self,
            _: &settings::Repo,
            _: &str,
        ) -> Result<Vec<(PrNumber, prw_types::CommitSha)>, prw_core::HostError> {
            unreachable!()
        }
        fn code_holds(&self, _: &settings::Repo, _: &str) -> Result<bool, prw_core::HostError> {
            unreachable!()
        }
        fn clone_repo(&self, _: &settings::Repo, _: &str) -> Result<(), prw_core::process::Failed> {
            unreachable!()
        }
        fn file_since(
            &self,
            _: &str,
            _: &prw_types::RepoSlug,
            _: &str,
            _: Option<String>,
        ) -> Result<(Option<String>, String), prw_core::HostError> {
            unreachable!()
        }
        fn login(&self, _: &str) -> Result<prw_types::GitLogin, prw_core::githost::Unread> {
            unreachable!()
        }
        fn unreadable(
            &self,
            _: &str,
            _: &prw_types::RepoSlug,
        ) -> Option<prw_core::githost::Unread> {
            unreachable!()
        }
        fn quick_login(
            &self,
            _: &str,
        ) -> Result<Option<prw_types::GitLogin>, prw_core::process::Failed> {
            unreachable!()
        }
        fn quick_repo(
            &self,
            _: &str,
            _: &prw_types::RepoSlug,
        ) -> Result<(), prw_core::process::Failed> {
            unreachable!()
        }
        fn signed_in(&self, _: &str) -> bool {
            unreachable!()
        }
        fn unreachable(&self, _: &str) -> bool {
            unreachable!()
        }
        fn sign_in(
            &self,
            _: &str,
            _: &str,
        ) -> Result<prw_types::GitLogin, prw_core::githost::SignInRefused> {
            unreachable!()
        }
        fn credential(&self, _: &str) -> Option<String> {
            unreachable!()
        }
        fn token_place(&self, _: &str) -> prw_core::tokens::TokenPlace {
            unreachable!()
        }
        fn token_page(&self, _: &str, _: &str) -> String {
            unreachable!()
        }
    }

    #[test]
    fn read_with_runs_known_batches_beside_list_capped_at_three() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{Arc, Barrier};

        let barrier = Arc::new(Barrier::new(3));
        let doc_b = Arc::clone(&barrier);
        let prs_b = Arc::clone(&barrier);
        let host = FakeHost {
            doc: Box::new(move |_, numbers| {
                assert_eq!(numbers.len(), 10);
                doc_b.wait();
                Ok(prw_core::githost::RepoDocument {
                    open: (1..=27).map(PrNumber::new).collect(),
                    batch: all(numbers),
                    branches: Vec::new(),
                    ..Default::default()
                })
            }),
            prs: Box::new(move |_, numbers| {
                if numbers[0].get() <= 25 {
                    prs_b.wait();
                }
                Ok(all(numbers))
            }),
        };

        let repo = settings::Repo {
            repo: "acme/big".parse().unwrap(),
            name: "big".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
        };
        let known: Vec<PrNumber> = (1..=25).map(PrNumber::new).collect();
        let (_, got) = super::super::Repo::new(&host, &repo, Duration::from_mins(4)).read(&known);
        let got = got.expect("read");
        assert_eq!(got.pictures.len(), 27);

        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let (a1, p1) = (Arc::clone(&active), Arc::clone(&peak));
        let (a2, p2) = (Arc::clone(&active), Arc::clone(&peak));
        let cap_host = FakeHost {
            doc: Box::new(move |_, numbers| {
                let now = a1.fetch_add(1, Ordering::SeqCst) + 1;
                p1.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(40));
                a1.fetch_sub(1, Ordering::SeqCst);
                Ok(prw_core::githost::RepoDocument {
                    open: (1..=40).map(PrNumber::new).collect(),
                    batch: all(numbers),
                    branches: Vec::new(),
                    ..Default::default()
                })
            }),
            prs: Box::new(move |_, numbers| {
                let now = a2.fetch_add(1, Ordering::SeqCst) + 1;
                p2.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(40));
                a2.fetch_sub(1, Ordering::SeqCst);
                Ok(all(numbers))
            }),
        };
        let forty: Vec<PrNumber> = (1..=40).map(PrNumber::new).collect();
        let _ = super::super::Repo::new(&cap_host, &repo, Duration::from_mins(4)).read(&forty);
        assert!(
            peak.load(Ordering::SeqCst) <= 3,
            "peak {}",
            peak.load(Ordering::SeqCst)
        );

        let mut empty_host = MockGitHost::new();
        empty_host
            .expect_repo_document()
            .withf(|_, numbers, _, _| numbers.is_empty())
            .times(1)
            .returning(|_, _, _, _| {
                Ok(prw_core::githost::RepoDocument {
                    open: vec![PrNumber::new(1)],
                    batch: PrBatch::default(),
                    branches: Vec::new(),
                    ..Default::default()
                })
            });
        empty_host
            .expect_prs()
            .withf(|_, numbers, _| numbers == [PrNumber::new(1)])
            .times(1)
            .returning(|_, numbers, _| Ok(all(numbers)));
        let (_, empty_got) =
            super::super::Repo::new(&empty_host, &repo, Duration::from_mins(4)).read(&[]);
        assert_eq!(empty_got.unwrap().pictures.len(), 1);

        let mut fail_host = MockGitHost::new();
        fail_host
            .expect_repo_document()
            .returning(|_, _, _, _| Err(prw_core::HostError::Said("list failed".into())));
        fail_host
            .expect_prs()
            .returning(|_, numbers, _| Ok(all(numbers)));
        let (_, fail_got) =
            super::super::Repo::new(&fail_host, &repo, Duration::from_mins(4)).read(&known);
        assert!(fail_got.is_err());
    }

    #[test]
    fn read_all_caps_concurrent_repos_at_twelve() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let (a, p) = (Arc::clone(&active), Arc::clone(&peak));
        let host = FakeHost {
            doc: Box::new(move |_, _| {
                let now = a.fetch_add(1, Ordering::SeqCst) + 1;
                p.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(50));
                a.fetch_sub(1, Ordering::SeqCst);
                Ok(prw_core::githost::RepoDocument::default())
            }),
            prs: Box::new(|_, numbers| Ok(all(numbers))),
        };

        let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
        let repos: Vec<settings::Repo> = (0..14)
            .map(|n| settings::Repo {
                repo: format!("acme/r{n}").parse().unwrap(),
                name: format!("r{n}").parse().unwrap(),
                host: String::new(),
                me: "me".parse().ok(),
                folder: String::new(),
            })
            .collect();
        let known = vec![Vec::new(); 14];
        let reads = crate::read::Repos::read_all(&conn, Some(&host), &repos, &known, &[], &[], 0);
        assert_eq!(reads.len(), 14);
        assert_eq!(peak.load(Ordering::SeqCst), 12);
    }

    #[test]
    fn read_with_stops_queued_batches_after_first_failure() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let calls = Arc::new(AtomicUsize::new(0));
        let doc_calls = Arc::clone(&calls);
        let prs_calls = Arc::clone(&calls);
        let host = FakeHost {
            doc: Box::new(move |_, _| {
                doc_calls.fetch_add(1, Ordering::SeqCst);
                Err(prw_core::HostError::Said("401".into()))
            }),
            prs: Box::new(move |_, numbers| {
                prs_calls.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(40));
                Ok(all(numbers))
            }),
        };
        let repo = settings::Repo {
            repo: "acme/big".parse().unwrap(),
            name: "big".parse().unwrap(),
            host: String::new(),
            me: "me".parse().ok(),
            folder: String::new(),
        };
        let sixty: Vec<PrNumber> = (1..=60).map(PrNumber::new).collect();
        let (_, got) = super::super::Repo::new(&host, &repo, Duration::from_mins(4)).read(&sixty);
        assert!(got.is_err());
        let seen = calls.load(Ordering::SeqCst);
        assert!(
            seen <= 3,
            "expected <= 3 calls after early failure, saw {seen}"
        );
    }
}
