use super::*;

fn pr(repo: &str, merged: bool, closed: bool) -> Pr {
    Pr {
        repo: repo.into(),
        number: "1".into(),
        merged,
        closed,
    }
}

#[test]
fn an_open_pr_counts_and_a_merged_one_only_when_it_changed_code() {
    let prs = [
        pr("open", false, false),
        pr("docs", true, false),
        pr("code", true, false),
        pr("shut", false, true),
    ];
    assert_eq!(
        Pr::repos_of(prs.iter(), |pr| pr.repo == "code"),
        ["open", "code"]
    );
}

#[test]
fn changes_code_ignores_docs_and_text_files_and_returns_false_without_reads() {
    use prw_core::prreads::MockPrReads;
    use serde_json::json;

    let root = std::env::temp_dir().join(format!("prw-prs-code-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let one = pr("orders", true, false);

    let mut docs_only = MockPrReads::new();
    docs_only.expect_files().times(1).returning(|_, _| {
        Ok(vec![
            "README.md".into(),
            "docs/guide.yaml".into(),
            "notes.txt".into(),
        ])
    });
    assert!(!one.changes_code(&dir, Some(&docs_only)));

    let mut with_code = MockPrReads::new();
    with_code
        .expect_files()
        .times(1)
        .returning(|_, _| Ok(vec!["README.md".into(), "src/main.rs".into()]));
    assert!(one.changes_code(&dir, Some(&with_code)));
    assert!(!one.changes_code(&dir, None));

    let _ = std::fs::remove_dir_all(root);
}
