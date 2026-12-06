use crate::queueworld;
use prw_dev::cmds::queuerename;
use queueworld::*;
use serde_json::{json, Value};
use std::fs;

fn write_raw(q: &prw_dev::queue::Queue, rel: &str, value: &Value) {
    let at = q.pairs.root.join(rel);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, serde_json::to_string_pretty(value).unwrap() + "\n").unwrap();
}

#[test]
fn rename_moves_drifted_merges_folds_strips_content_and_is_idempotent() {
    let w = ready("rename-content");
    write_raw(
        &w.q,
        "app/drifted.json",
        &json!({
            "id": "drifted",
            "title": "Drifted item.",
            "size": "S",
            "kind": "bug",
            "lane": "app",
            "content": ["items/old-name.md"],
            "queued": "2026-12-01 10:00",
            "steps": [{"id": "s1", "title": "Step", "content": ["items/old-name.md"]}]
        }),
    );
    fs::create_dir_all(w.q.pairs.root.join("items")).unwrap();
    fs::write(
        w.q.pairs.root.join("items/old-name.md"),
        "Words of drifted.\n",
    )
    .unwrap();

    write_raw(
        &w.q,
        "done/tools/folded.json",
        &json!({
            "id": "folded",
            "title": "Folded three.",
            "size": "L",
            "kind": "behaviour",
            "lane": "tools",
            "content": ["items/p1.md", "items/p2.md", "items/p3.md"],
            "done": {"sha": "abc1234"}
        }),
    );
    fs::write(
        w.q.pairs.root.join("items/p1.md"),
        "One.\nBuilt in 3 parts: (1) One; (2) Two; (3) Three.\n",
    )
    .unwrap();
    fs::write(w.q.pairs.root.join("items/p2.md"), "Two.\n").unwrap();
    fs::write(w.q.pairs.root.join("items/p3.md"), "Three.\n").unwrap();

    put(
        &w.q,
        "parked",
        "bugs",
        "right",
        "Already right.",
        json!({"parked": {"at": "2026-12-01 11:00", "why": "waits"}}),
        false,
    );
    let right_json_before =
        fs::read_to_string(w.q.pairs.root.join("parked/bugs/right.json")).unwrap();
    let right_md_before = fs::read_to_string(w.q.pairs.root.join("items/right.md")).unwrap();
    assert!(w.q.branch.save("legacy items"));

    let out = queuerename::run_on(&w.q).unwrap();
    assert!(out.contains("updated 2 item(s)"), "{out}");

    assert!(!w.q.pairs.root.join("items/old-name.md").exists());
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/drifted.md")).unwrap(),
        "Words of drifted.\n"
    );
    let drifted = json_of(&w.q, "app/drifted.json");
    assert!(drifted.get("content").is_none());
    assert!(drifted["steps"][0].get("content").is_none());

    for old in ["items/p1.md", "items/p2.md", "items/p3.md"] {
        assert!(!w.q.pairs.root.join(old).exists(), "{old}");
    }
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/folded.md")).unwrap(),
        "One.\nBuilt in 3 parts: (1) One; (2) Two; (3) Three.\n\nPart 2\n\nTwo.\n\nPart 3\n\nThree.\n"
    );
    assert!(json_of(&w.q, "done/tools/folded.json")
        .get("content")
        .is_none());

    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("parked/bugs/right.json")).unwrap(),
        right_json_before
    );
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/right.md")).unwrap(),
        right_md_before
    );

    let rev = git(&w.origin, &["rev-parse", "queue"]);
    let second = queuerename::run_on(&w.q).unwrap();
    assert_eq!(second, "queue-rename-content: nothing to change");
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), rev);
}

#[test]
fn rename_refuses_on_collision_and_writes_nothing() {
    let w = ready("rename-collision");
    write_raw(
        &w.q,
        "app/alpha.json",
        &json!({
            "id": "alpha",
            "title": "Alpha.",
            "size": "S",
            "kind": "bug",
            "lane": "app",
            "content": ["items/other.md"]
        }),
    );
    write_raw(
        &w.q,
        "later/bugs/beta.json",
        &json!({
            "id": "beta",
            "title": "Beta.",
            "size": "S",
            "kind": "bug",
            "lane": "bugs",
            "content": ["items/alpha.md"]
        }),
    );
    fs::create_dir_all(w.q.pairs.root.join("items")).unwrap();
    fs::write(w.q.pairs.root.join("items/other.md"), "Alpha body.\n").unwrap();
    fs::write(w.q.pairs.root.join("items/alpha.md"), "Beta body.\n").unwrap();
    assert!(w.q.branch.save("collision"));

    let rev = git(&w.origin, &["rev-parse", "queue"]);
    let err = queuerename::run_on(&w.q).unwrap_err().to_string();
    assert!(
        err.contains("app/alpha.json") && err.contains("later/bugs/beta.json"),
        "{err}"
    );
    assert_eq!(git(&w.origin, &["rev-parse", "queue"]), rev);
    assert_eq!(
        fs::read_to_string(w.q.pairs.root.join("items/alpha.md")).unwrap(),
        "Beta body.\n"
    );
    assert!(w.q.pairs.root.join("items/other.md").exists());
}
