use proptest::prelude::*;
use prw_types::PrNumber;
use serde_json::{json, Value};
use testkit::Whole;

use super::PrAnswer;

const NUMBERS: [u64; 2] = [7, 8];

fn answer() -> Value {
    let node = |number: u64| {
        let mut node = Whole::pr();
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
    prs: Vec<(u64, String)>,
    cut: Vec<u64>,
}

fn read(text: &str) -> Option<Read> {
    let numbers: Vec<PrNumber> = NUMBERS.into_iter().map(PrNumber::new).collect();
    let batch = PrAnswer::read(text).ok()?.batch(&numbers);
    let mut read = Read {
        main: batch.main,
        prs: Vec::new(),
        cut: Vec::new(),
    };
    for pr in batch.prs {
        match pr.result {
            Ok(Some(one)) => read.prs.push((pr.key.get(), format!("{one:?}"))),
            Ok(None) => {}
            Err(_) => read.cut.push(pr.key.get()),
        }
    }
    Some(read)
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
            for (number, pr) in &truth.prs {
                let same = read.prs.iter().any(|(at, one)| at == number && one == pr);
                prop_assert!(read.cut.contains(number) || same, "PR {} from {}", number, text);
            }
        }
    }
}

#[test]
fn a_batch_with_no_default_branch_key_is_an_error() {
    let mut cut = answer();
    cut["data"]["repository"]
        .as_object_mut()
        .expect("the repository")
        .remove("defaultBranchRef");
    assert!(PrAnswer::read(&cut.to_string()).is_err());
}

fn long_answer(total: u64, nodes: usize) -> Value {
    let mut node = Whole::pr();
    node["number"] = json!(7);
    let first = node["reviewThreads"]["nodes"][0].clone();
    node["reviewThreads"]["totalCount"] = json!(total);
    node["reviewThreads"]["nodes"] = json!(vec![first; nodes]);
    json!({"data": {"repository": {"defaultBranchRef": {"name": "main"}, "pr7": node}}})
}

#[test]
fn a_pr_with_more_threads_than_asked_is_named_and_not_read_as_whole() {
    let numbers = [PrNumber::new(7)];
    let text = long_answer(25, 20).to_string();
    let answer = PrAnswer::read(&text).expect("the answer");
    assert_eq!(answer.long_threads(&numbers), numbers.to_vec());
    let batch = answer.batch(&numbers);
    let why = batch.prs[0]
        .result
        .as_ref()
        .expect_err("a cut read")
        .to_string();
    assert!(why.contains("20 of 25 nodes"), "{why}");
    let short = long_answer(7, 7).to_string();
    let answer = PrAnswer::read(&short).expect("the answer");
    assert_eq!(answer.long_threads(&numbers), Vec::<PrNumber>::new());
}

fn probe_node(number: u64) -> Value {
    json!({
        "number": number,
        "updatedAt": "2026-12-20T00:00:00Z",
        "headRefOid": "head111122223333444455556666777788889999",
        "baseRefName": "main",
        "baseRefOid": "base111122223333444455556666777788889999",
        "isDraft": false,
        "closed": false,
        "merged": false,
        "mergeable": "MERGEABLE",
        "mergeStateStatus": "BLOCKED",
        "reviewDecision": "REVIEW_REQUIRED",
        "reviewRequests": {"totalCount": 1},
        "timelineItems": {"totalCount": 2},
        "reviewThreads": {
            "totalCount": 2,
            "nodes": [
                {"id": "T1", "isResolved": false, "isOutdated": false, "comments": {"totalCount": 1}},
                {"id": "T2", "isResolved": true, "isOutdated": false, "comments": {"totalCount": 3}}
            ]
        },
        "comments": {
            "totalCount": 2,
            "nodes": [
                {"id": "C1", "isMinimized": false},
                {"id": "C2", "isMinimized": true}
            ]
        },
        "reviews": {
            "totalCount": 2,
            "nodes": [
                {"id": "R1", "state": "APPROVED"},
                {"id": "R2", "state": "COMMENTED"}
            ]
        },
        "commits": {
            "nodes": [{
                "commit": {
                    "oid": "head111122223333444455556666777788889999",
                    "statusCheckRollup": {
                        "state": "FAILURE",
                        "contexts": {
                            "totalCount": 2,
                            "nodes": [
                                {"__typename": "CheckRun", "name": "test", "status": "COMPLETED", "conclusion": "SUCCESS"},
                                {"__typename": "StatusContext", "context": "deploy", "state": "FAILURE"}
                            ]
                        }
                    }
                }
            }]
        }
    })
}

fn probe_answer(pr7: &Value) -> Value {
    json!({
        "data": {
            "repository": {
                "defaultBranchRef": {"name": "main", "target": {"oid": "aaaa111122223333444455556666777788889999"}},
                "pushedAt": "2026-12-20T01:00:00Z",
                "pullRequests": {
                    "pageInfo": {"hasNextPage": false, "endCursor": null},
                    "nodes": [{"number": 7}, {"number": 8}]
                },
                "mainRuns": {
                    "target": {
                        "oid": "aaaa111122223333444455556666777788889999",
                        "statusCheckRollup": {
                            "state": "SUCCESS",
                            "contexts": {
                                "totalCount": 2,
                                "nodes": [
                                    {"__typename": "CheckRun", "name": "build", "status": "COMPLETED", "conclusion": "SUCCESS"},
                                    {"__typename": "StatusContext", "context": "ci/lint", "state": "SUCCESS"}
                                ]
                            }
                        }
                    }
                },
                "pr7": pr7,
                "pr8": null,
                "m10": {"headRef": {"target": {"oid": "cccc111122223333444455556666777788889999"}}},
                "m11": {"headRef": null}
            }
        }
    })
}

#[test]
fn probe_reads_signs_ran_main_runs_and_skips_gone_pr() {
    let text = probe_answer(&probe_node(7)).to_string();
    let read = PrAnswer::read(&text)
        .expect("read")
        .probe(
            &[PrNumber::new(7), PrNumber::new(8)],
            &[PrNumber::new(10), PrNumber::new(11)],
        )
        .expect("probe");
    assert_eq!(read.probe.main, "main");
    assert_eq!(
        read.probe
            .main_sha
            .as_ref()
            .map(prw_types::CommitSha::as_str),
        Some("aaaa111122223333444455556666777788889999")
    );
    assert_eq!(read.probe.pushed_at, "2026-12-20T01:00:00Z");
    assert_eq!(read.probe.open, vec![PrNumber::new(7), PrNumber::new(8)]);
    assert!(read.probe.prs.contains_key(&PrNumber::new(7)));
    assert!(!read.probe.prs.contains_key(&PrNumber::new(8)));
    assert_eq!(
        read.probe.prs[&PrNumber::new(7)].ran(),
        vec!["test", "deploy"]
    );
    assert_eq!(
        read.probe.main_runs.oid,
        "aaaa111122223333444455556666777788889999"
    );
    assert_eq!(read.probe.main_runs.contexts.len(), 2);
    assert_eq!(
        read.probe.merged_tips.get(&PrNumber::new(10)),
        Some(&"cccc111122223333444455556666777788889999".parse().ok())
    );
    assert_eq!(read.probe.merged_tips.get(&PrNumber::new(11)), Some(&None));
}

#[test]
fn probe_prs_parses_chunk_without_pull_requests_skips_null_and_rejects_garbled() {
    let chunk = json!({
        "data": {
            "repository": {
                "pr7": probe_node(7),
                "pr8": null
            }
        }
    });
    let prs = PrAnswer::read_probe_prs(&chunk.to_string(), &[PrNumber::new(7), PrNumber::new(8)])
        .expect("probe chunk");
    assert_eq!(prs.len(), 1);
    assert!(prs.contains_key(&PrNumber::new(7)));
    assert!(!prs.contains_key(&PrNumber::new(8)));
    assert_eq!(prs[&PrNumber::new(7)].ran(), vec!["test", "deploy"]);

    assert!(PrAnswer::read_probe_prs("{not json", &[PrNumber::new(7)]).is_err());
    let bad_node = json!({
        "data": {
            "repository": {
                "pr7": {"reviewThreads": "not-an-object"}
            }
        }
    });
    assert!(PrAnswer::read_probe_prs(&bad_node.to_string(), &[PrNumber::new(7)]).is_err());
}

#[test]
fn a_merged_pr_read_with_no_word_on_its_branch_is_an_error_not_a_gone_branch() {
    let mut answer = probe_answer(&probe_node(7));
    answer["data"]["repository"]["m10"] = json!({});
    let read = PrAnswer::read(&answer.to_string())
        .expect("read")
        .probe(&[PrNumber::new(7)], &[PrNumber::new(10)]);
    assert!(read.is_err());
}

#[test]
fn probe_fingerprint_changes_for_each_tracked_field_and_is_stable() {
    struct Mutation {
        label: &'static str,
        apply: fn(&mut Value),
    }

    let parse_pr = |pr: Value| {
        let text = probe_answer(&pr).to_string();
        PrAnswer::read(&text)
            .expect("read")
            .probe(&[PrNumber::new(7)], &[])
            .expect("probe")
            .probe
    };
    let base_probe = parse_pr(probe_node(7));
    let base_fp = base_probe.prs[&PrNumber::new(7)].fingerprint();
    let again_probe = parse_pr(probe_node(7));
    assert_eq!(again_probe.prs[&PrNumber::new(7)].fingerprint(), base_fp);
    assert_eq!(
        again_probe.main_runs.fingerprint(),
        base_probe.main_runs.fingerprint()
    );

    let mut reordered = probe_node(7);
    reordered["reviewThreads"]["nodes"]
        .as_array_mut()
        .unwrap()
        .reverse();
    reordered["comments"]["nodes"]
        .as_array_mut()
        .unwrap()
        .reverse();
    reordered["reviews"]["nodes"]
        .as_array_mut()
        .unwrap()
        .reverse();
    reordered["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"]
        .as_array_mut()
        .unwrap()
        .reverse();
    assert_eq!(
        parse_pr(reordered).prs[&PrNumber::new(7)].fingerprint(),
        base_fp
    );

    let mutations = [
        Mutation {
            label: "thread resolved",
            apply: |pr| {
                pr["reviewThreads"]["nodes"][0]["isResolved"] = json!(true);
            },
        },
        Mutation {
            label: "thread reply count",
            apply: |pr| {
                pr["reviewThreads"]["nodes"][0]["comments"]["totalCount"] = json!(2);
            },
        },
        Mutation {
            label: "comment minimized",
            apply: |pr| {
                pr["comments"]["nodes"][0]["isMinimized"] = json!(true);
            },
        },
        Mutation {
            label: "review dismissed",
            apply: |pr| {
                pr["reviews"]["nodes"][0]["state"] = json!("DISMISSED");
            },
        },
        Mutation {
            label: "check conclusion with same rollup state",
            apply: |pr| {
                pr["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"][0]
                    ["conclusion"] = json!("FAILURE");
            },
        },
        Mutation {
            label: "reviewDecision",
            apply: |pr| {
                pr["reviewDecision"] = json!("APPROVED");
            },
        },
        Mutation {
            label: "head oid",
            apply: |pr| {
                pr["headRefOid"] = json!("head999922223333444455556666777788889999");
            },
        },
        Mutation {
            label: "base oid",
            apply: |pr| {
                pr["baseRefOid"] = json!("base999922223333444455556666777788889999");
            },
        },
        Mutation {
            label: "review request removed with same count",
            apply: |pr| {
                pr["timelineItems"]["totalCount"] = json!(3);
            },
        },
    ];
    for mutation in mutations {
        let mut changed = probe_node(7);
        (mutation.apply)(&mut changed);
        assert_ne!(
            parse_pr(changed).prs[&PrNumber::new(7)].fingerprint(),
            base_fp,
            "{}",
            mutation.label
        );
    }

    let mut main_oid_changed = probe_answer(&probe_node(7));
    main_oid_changed["data"]["repository"]["mainRuns"]["target"]["oid"] =
        json!("bbbb111122223333444455556666777788889999");
    let main_oid_probe = PrAnswer::read(&main_oid_changed.to_string())
        .unwrap()
        .probe(&[PrNumber::new(7)], &[])
        .unwrap()
        .probe;
    assert_ne!(
        main_oid_probe.main_runs.fingerprint(),
        base_probe.main_runs.fingerprint()
    );

    let mut main_run_changed = probe_answer(&probe_node(7));
    main_run_changed["data"]["repository"]["mainRuns"]["target"]["statusCheckRollup"]["contexts"]
        ["nodes"][0]["conclusion"] = json!("FAILURE");
    let main_run_probe = PrAnswer::read(&main_run_changed.to_string())
        .unwrap()
        .probe(&[PrNumber::new(7)], &[])
        .unwrap()
        .probe;
    assert_ne!(
        main_run_probe.main_runs.fingerprint(),
        base_probe.main_runs.fingerprint()
    );
}
