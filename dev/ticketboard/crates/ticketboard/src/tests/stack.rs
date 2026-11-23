use serde_json::{json, Value};

use crate::board::board;
use crate::fake::Fake;

#[test]
fn every_open_branch_from_its_repos_default_branch_up_two_stacks_in_one_repo_the_default_branch_by_its_real_name(
) {
    let b = board(&Fake::new(), "");
    let shown: Vec<_> = b
        .stack
        .iter()
        .map(|c| {
            let nodes: Vec<_> = c
                .nodes
                .iter()
                .map(|n| (n.number, n.key.as_str(), n.mine))
                .collect();
            (c.repo.as_str(), c.base.as_str(), nodes)
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("acme-platform", "main", vec![(Some(353), "ABC-101", true)]), // on main alone: a chain of one
            (
                "acme-invoices",
                "main",
                vec![
                    (Some(149), "ABC-98", false),
                    (Some(150), "ABC-99", false),
                    (Some(152), "ABC-102", true)
                ]
            )
        ]
    );
    let mut p: Value = Fake::new().fact("prs");
    p["feature/ABC-103"] = json!({"number": 153, "state": "OPEN", "baseRefName": "develop", "headRefOid": "x",
            "title": "[ABC-103] Tests", "url": "https://github.example/acme/acme-invoices/pull/153"});
    p["feature/ABC-98"]["baseRefName"] = json!("develop");
    let fake = Fake::new().with(
        json!({"prs": p, "default_branch": {"acme-invoices": "develop"}}),
        Value::Null,
    );
    let numbers: Vec<_> = board(&fake, "")
        .stack
        .into_iter()
        .filter(|c| c.repo == "acme-invoices")
        .map(|c| {
            (
                c.base,
                c.nodes
                    .into_iter()
                    .filter_map(|n| n.number)
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        numbers,
        [
            ("develop".to_string(), vec![149, 150, 152]),
            ("develop".to_string(), vec![153])
        ]
    );
}
