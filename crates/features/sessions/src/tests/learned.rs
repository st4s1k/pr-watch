use super::*;
use std::path::PathBuf;

struct Sandbox {
    path: PathBuf,
    state_dir: StateDir,
    conn: Db,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let path = std::env::temp_dir().join(format!("prw-learned-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let conn = prw_store::store::open(&state_dir.db()).unwrap();
        Sandbox {
            path,
            state_dir,
            conn,
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn pr(key: &str) -> PrKey {
    key.parse().unwrap()
}

#[test]
fn add_merge_refine_delete_and_render_atomic_files() {
    let sb = Sandbox::new("crud");
    assert_eq!(LearnedRules::sanitize_repo("../acme/api"), "acme-api");
    assert_eq!(
        LearnedRules::sanitize_repo("learned-all"),
        "repo-learned-all"
    );
    assert_eq!(LearnedRules::sanitize_repo("///"), "repo-unnamed");

    let rev1 = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#12"),
        &[
            LearnedOp::Add {
                text: "Keep SQL queries parameterized".into(),
            },
            LearnedOp::Add {
                text: "Use bind parameters for SQL queries".into(),
            },
            LearnedOp::Add {
                text: "Avoid wildcard imports".into(),
            },
        ],
        1_700_000_000,
    )
    .unwrap()
    .unwrap();
    assert_eq!(rev1.after_repo.len(), 3);

    let rev2 = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#13"),
        &[
            LearnedOp::Merge {
                ids: vec!["r1".into(), "r2".into()],
                text: "Parameterize SQL queries, except schema migrations".into(),
            },
            LearnedOp::Refine {
                id: "r3".into(),
                text: "Avoid wildcard imports in library crates".into(),
            },
        ],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    assert_eq!(rev2.after_repo.len(), 2);

    let rev3 = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#14"),
        &[LearnedOp::Delete {
            id: "r3".into(),
            reason: "No longer applies".into(),
        }],
        1_700_000_200,
    )
    .unwrap()
    .unwrap();
    assert_eq!(rev3.after_repo.len(), 1);

    let file = LearnedRules::repo_path(&sb.state_dir, "api");
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "- Parameterize SQL queries, except schema migrations\n"
    );
    let listed = LearnedRules::listed(&sb.state_dir, &["api".into()]);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["scope"], "api");
    assert_eq!(listed[0]["count"], 1);
    assert_eq!(listed[0]["watched"], true);
}

#[test]
fn undo_by_rev_id_restores_exact_snapshot_across_multiple_revisions() {
    let sb = Sandbox::new("undo");
    let rev1 = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#1"),
        &[LearnedOp::Add {
            text: "First rule".into(),
        }],
        1_700_000_000,
    )
    .unwrap()
    .unwrap();
    let rev2 = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#2"),
        &[LearnedOp::Add {
            text: "Second rule".into(),
        }],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();

    LearnedRules::undo(&sb.conn, &sb.state_dir, &rev2.rev_id, 1_700_000_200).unwrap();
    let after_undo_2 = LearnedRules::read(&sb.conn, "api").unwrap();
    assert_eq!(after_undo_2.len(), 1);
    assert_eq!(after_undo_2[0].text, "First rule");
    assert_eq!(
        std::fs::read_to_string(LearnedRules::repo_path(&sb.state_dir, "api")).unwrap(),
        "- First rule\n"
    );

    let double_undo = LearnedRules::undo(&sb.conn, &sb.state_dir, &rev2.rev_id, 1_700_000_300);
    assert!(double_undo.is_err());

    LearnedRules::undo(&sb.conn, &sb.state_dir, &rev1.rev_id, 1_700_000_400).unwrap();
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap(), Vec::new());
    assert!(!LearnedRules::repo_path(&sb.state_dir, "api").exists());
}

#[test]
fn staged_promote_waits_for_confirmation_then_applies_or_dismisses() {
    let sb = Sandbox::new("promote");
    LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#5"),
        &[LearnedOp::Add {
            text: "Return early on invalid input".into(),
        }],
        1_700_000_000,
    )
    .unwrap();
    let staged = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#6"),
        &[LearnedOp::Promote {
            id: "r1".into(),
            text: "Return early on invalid input".into(),
        }],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    assert_eq!(LearnedRules::read_all(&sb.conn).unwrap(), Vec::new());
    assert!(!LearnedRules::all_path(&sb.state_dir).exists());

    let promoted =
        LearnedRules::resolve_promote(&sb.conn, &sb.state_dir, &staged.rev_id, true, 1_700_000_200)
            .unwrap()
            .unwrap();
    assert_eq!(promoted.after_all.len(), 1);
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap(), Vec::new());
    assert_eq!(
        std::fs::read_to_string(LearnedRules::all_path(&sb.state_dir)).unwrap(),
        "- Return early on invalid input\n"
    );

    LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("web#7"),
        &[LearnedOp::Add {
            text: "Escape HTML attributes".into(),
        }],
        1_700_000_300,
    )
    .unwrap();
    let dismissed_rev = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("web#8"),
        &[LearnedOp::Promote {
            id: "r1".into(),
            text: "Escape HTML attributes".into(),
        }],
        1_700_000_400,
    )
    .unwrap()
    .unwrap();
    assert!(LearnedRules::resolve_promote(
        &sb.conn,
        &sb.state_dir,
        &dismissed_rev.rev_id,
        false,
        1_700_000_500,
    )
    .unwrap()
    .is_none());
    assert_eq!(LearnedRules::read(&sb.conn, "web").unwrap().len(), 1);
    assert_eq!(LearnedRules::read_all(&sb.conn).unwrap().len(), 1);
}

#[test]
fn undo_clears_and_blocks_pending_promote() {
    let sb = Sandbox::new("undo-promote");
    LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#1"),
        &[LearnedOp::Add {
            text: "Rule one".into(),
        }],
        1_700_000_000,
    )
    .unwrap();
    let rev = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#2"),
        &[
            LearnedOp::Add {
                text: "Rule two".into(),
            },
            LearnedOp::Promote {
                id: "r1".into(),
                text: "Rule one".into(),
            },
        ],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    LearnedRules::undo(&sb.conn, &sb.state_dir, &rev.rev_id, 1_700_000_200).unwrap();

    let rows = LearnedRules::activity_rows_on(&sb.conn, &[]);
    let undone_row = rows
        .iter()
        .find(|row| {
            row["undone"] == true && row["text"].as_str().is_some_and(|t| t.contains("Rule two"))
        })
        .unwrap();
    assert!(undone_row["promote_id"].is_null(), "{undone_row}");

    let err =
        LearnedRules::resolve_promote(&sb.conn, &sb.state_dir, &rev.rev_id, true, 1_700_000_300);
    assert!(err.is_err());
    assert_eq!(LearnedRules::read_all(&sb.conn).unwrap(), Vec::new());
    assert!(!LearnedRules::all_path(&sb.state_dir).exists());
}

#[test]
fn multiple_promotes_in_one_pass_only_stage_and_log_first() {
    let sb = Sandbox::new("multi-promote");
    LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#1"),
        &[
            LearnedOp::Add {
                text: "Rule A".into(),
            },
            LearnedOp::Add {
                text: "Rule B".into(),
            },
        ],
        1_700_000_000,
    )
    .unwrap();
    let rev = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#2"),
        &[
            LearnedOp::Promote {
                id: "r1".into(),
                text: "Rule A".into(),
            },
            LearnedOp::Promote {
                id: "r2".into(),
                text: "Rule B".into(),
            },
        ],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    assert_eq!(rev.pending_promote.as_ref().unwrap().rule_id, "r1");
    assert_eq!(rev.detail.matches("promote ").count(), 1, "{}", rev.detail);
    assert_eq!(
        rev.summary.matches("asked to move").count(),
        1,
        "{}",
        rev.summary
    );
}

#[test]
fn concurrent_writes_keep_markdown_in_sync_with_db() {
    let sb = Sandbox::new("concurrent");
    let dir_a = sb.state_dir.clone();
    let dir_b = sb.state_dir.clone();
    let t1 = std::thread::spawn(move || {
        let conn = prw_store::store::open(&dir_a.db()).unwrap();
        for i in 0..15 {
            LearnedRules::apply_ops(
                &conn,
                &dir_a,
                &pr("api#1"),
                &[LearnedOp::Add {
                    text: format!("Thread one rule {i}"),
                }],
                1_700_000_000 + i,
            )
            .unwrap();
        }
    });
    let t2 = std::thread::spawn(move || {
        let conn = prw_store::store::open(&dir_b.db()).unwrap();
        for i in 0..15 {
            LearnedRules::replace_text(
                &conn,
                &dir_b,
                "api",
                &format!("- Replaced batch {i}\n"),
                1_700_001_000 + i,
            )
            .unwrap();
        }
    });
    t1.join().unwrap();
    t2.join().unwrap();
    let db_rules = LearnedRules::read(&sb.conn, "api").unwrap();
    let disk =
        std::fs::read_to_string(LearnedRules::repo_path(&sb.state_dir, "api")).unwrap_or_default();
    assert_eq!(disk, LearnedRules::render_markdown(&db_rules));
}

#[test]
fn replace_text_and_clear_scope_write_undoable_revisions() {
    let sb = Sandbox::new("edit");
    let rev = LearnedRules::replace_text(
        &sb.conn,
        &sb.state_dir,
        "api",
        "- Keep handlers small\n- Validate inputs early\n",
        1_700_000_000,
    )
    .unwrap()
    .unwrap();
    assert_eq!(rev.after_repo.len(), 2);
    assert_eq!(
        std::fs::read_to_string(LearnedRules::repo_path(&sb.state_dir, "api")).unwrap(),
        "- Keep handlers small\n- Validate inputs early\n"
    );

    let cleared = LearnedRules::clear_scope(&sb.conn, &sb.state_dir, "api", 1_700_000_100)
        .unwrap()
        .unwrap();
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap(), Vec::new());
    assert!(!LearnedRules::repo_path(&sb.state_dir, "api").exists());

    LearnedRules::undo(&sb.conn, &sb.state_dir, &cleared.rev_id, 1_700_000_200).unwrap();
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap().len(), 2);
    assert!(LearnedRules::repo_path(&sb.state_dir, "api").exists());
}

#[test]
fn repeat_on_all_rule_does_not_collide_with_repo_r1() {
    let sb = Sandbox::new("repeat-all-prefix");
    LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#1"),
        &[LearnedOp::Add {
            text: "Global rule one".into(),
        }],
        1_700_000_000,
    )
    .unwrap();
    let promote_rev = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#2"),
        &[LearnedOp::Promote {
            id: "r1".into(),
            text: "Global rule one".into(),
        }],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    LearnedRules::resolve_promote(
        &sb.conn,
        &sb.state_dir,
        &promote_rev.rev_id,
        true,
        1_700_000_200,
    )
    .unwrap()
    .unwrap();

    let all_rules = LearnedRules::read_all(&sb.conn).unwrap();
    assert_eq!(all_rules.len(), 1);
    assert_eq!(all_rules[0].id, "a1");

    LearnedRules::replace_text(
        &sb.conn,
        &sb.state_dir,
        crate::learned::ALL_SCOPE,
        "- Global rule one\n- Global rule two\n",
        1_700_000_250,
    )
    .unwrap();
    let all_rules = LearnedRules::read_all(&sb.conn).unwrap();
    assert_eq!(all_rules.len(), 2);
    assert_eq!(all_rules[1].id, "a2");

    LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#3"),
        &[LearnedOp::Add {
            text: "Repo rule one".into(),
        }],
        1_700_000_300,
    )
    .unwrap();
    let repo_rules = LearnedRules::read(&sb.conn, "api").unwrap();
    assert_eq!(repo_rules.len(), 1);
    assert_eq!(repo_rules[0].id, "r1");
    assert_eq!(repo_rules[0].hits, 1);

    let repeat_rev = LearnedRules::apply_ops(
        &sb.conn,
        &sb.state_dir,
        &pr("api#9"),
        &[LearnedOp::Repeat {
            id: "a1".into(),
            note: "repeated global rule".into(),
        }],
        1_700_000_400,
    )
    .unwrap()
    .unwrap();
    assert!(repeat_rev.repeat);
    assert_eq!(LearnedRules::read_all(&sb.conn).unwrap()[0].hits, 2);
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap()[0].hits, 1);
}
