//! A PR is a type: `PullRequest` holds its key, its row and its state, and its actions are methods. A PR built from a
//! stored row gives back the key, the state and the picture that were stored; no code outside the pr and tickets
//! crates names a state of the PR table or reads its flow by a free function.
use std::fs;
use std::path::{Path, PathBuf};

use prw_core::door::Machine;
use prw_core::store;
use prw_core::table::Registry;
use prw_pr::engine::Ctx;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use serde_json::json;
use testkit::Sandbox;

use crate::common::PRW;

fn sandbox() -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "check_interval": 120, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    );
    s
}

#[test]
fn a_pr_built_from_a_stored_row_gives_back_the_same_key_state_and_picture() {
    let s = sandbox();
    let picture = json!({
        "key": "orders#182", "mine": true, "head": "h1", "base": "main", "main": "main", "findings": 1,
        "reviews": [{"by": "me", "state": "COMMENTED", "head": "h1", "mine": true}],
    });
    let body = json!({"pictures": [picture]}).to_string();
    let run = s.prw_with(&[], &body, &["state", "pictures", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);

    let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
    let mut reg = Registry::default();
    prw_pr::register(&mut reg);
    let ctx = Ctx {
        conn: &mut conn,
        reg: &reg,
        now: 0,
        auto_fix: true,
        auto_push: true,
        auto_merge: false,
    };
    let pr = PullRequest::load(&ctx, "orders#182").unwrap();
    assert_eq!(pr.key(), "orders#182");
    assert_eq!(pr.state(), Pr::Fixing);
    assert_eq!(pr.id(), "fixing");
    assert_eq!(pr.kept().state, "fixing");
    assert!(pr.is_open());
    let again = pr.picture(&ctx).unwrap();
    assert_eq!(
        (again.key.as_str(), again.head.as_str()),
        ("orders#182", "h1")
    );
    assert_eq!(again.findings, 1);
    assert!(PullRequest::is_open_at(&ctx, "orders#182"));
    assert!(!PullRequest::is_open_at(&ctx, "orders#999"));
    assert!(PullRequest::load(&ctx, "orders#999").is_err());
}

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn no_file_outside_the_pr_and_tickets_crates_names_a_state_of_a_pr() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for folder in fs::read_dir(crates.join("features")).unwrap().flatten() {
        if !["pr", "tickets"].contains(&folder.file_name().to_str().unwrap()) {
            sources(&folder.path().join("src"), &mut files);
        }
    }
    sources(&crates.join("core/src"), &mut files);
    sources(&crates.join("prw/src"), &mut files);
    let state = state_words();
    let naming: Vec<String> = files
        .iter()
        .filter(|path| {
            let code = fs::read_to_string(path).unwrap();
            state.iter().any(|word| code.contains(word))
        })
        .map(|path| path.display().to_string())
        .collect();
    assert!(
        naming.is_empty(),
        "{naming:?} name a state of a PR: ask the PullRequest (`is_open`, `start_review`, ...) or add a method"
    );
}

/// The words that name a state of the PR table, or its flow by a free function, in a source file.
fn state_words() -> Vec<String> {
    let mut words: Vec<String> = Pr::ALL
        .iter()
        .map(|state| format!("Pr::{state:?}"))
        .collect();
    words.extend(
        [
            "prw_pr::flow::pick",
            "prw_pr::flow::takes",
            "prw_pr::flow::next",
            "prw_pr::pr::Pr",
        ]
        .map(String::from),
    );
    words
}
