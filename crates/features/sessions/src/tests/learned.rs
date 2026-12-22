use super::*;
use prw_types::fresh_dir;
use std::path::PathBuf;

const REWRITTEN_OR_REMOVED_SINCE: &str =
    "A later change rewrote or removed this rule. Undo that change first.";

struct Sandbox {
    path: PathBuf,
    state_dir: StateDir,
    conn: Db,
}

impl Sandbox {
    fn new(name: &str) -> Sandbox {
        let path = fresh_dir(&format!("prw-learned-{name}"));
        let state_dir = StateDir::new(&path);
        let conn = prw_store::store::open(&state_dir.db()).unwrap();
        Sandbox {
            path,
            state_dir,
            conn,
        }
    }

    fn apply(&self, key: &str, op: LearnedOp, now: i64) -> LearnedRevision {
        LearnedRules::apply_ops(&self.conn, &self.state_dir, &pr(key), &[op], now)
            .unwrap()
            .unwrap()
    }

    fn add(&self, key: &str, text: &str, now: i64) -> LearnedRevision {
        self.apply(key, LearnedOp::Add { text: text.into() }, now)
    }

    fn move_to_every_repo(&self, key: &str, text: &str, now: i64) -> LearnedRevision {
        let asked = self.apply(
            key,
            LearnedOp::Promote {
                id: "r1".into(),
                text: text.into(),
            },
            now,
        );
        LearnedRules::resolve_promote(&self.conn, &self.state_dir, &asked.rev_id, true, now + 1)
            .unwrap()
            .unwrap()
    }

    fn undo(&self, rev: &LearnedRevision, now: i64) -> Result<LearnedRevision, Failure> {
        LearnedRules::undo(&self.conn, &self.state_dir, &rev.rev_id, now)
    }

    fn texts(&self, scope: &str) -> Vec<String> {
        LearnedRules::read(&self.conn, scope)
            .unwrap()
            .into_iter()
            .map(|rule| rule.text)
            .collect()
    }

    fn file(&self, repo: &str) -> String {
        std::fs::read_to_string(LearnedRules::repo_path(&self.state_dir, repo)).unwrap()
    }

    fn offers_undo(&self, rev: &LearnedRevision) -> bool {
        LearnedRules::activity_rows_on_typed(&self.conn, &[])
            .iter()
            .any(|row| row.rev_id.as_deref() == Some(rev.rev_id.as_str()))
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
    let listed = LearnedRules::listed_typed(&sb.state_dir, &["api".into()]).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].scope, "api");
    assert_eq!(listed[0].count, 1);
    assert!(listed[0].watched);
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

    let rows = LearnedRules::activity_rows_on_typed(&sb.conn, &[]);
    let undone_row = rows
        .iter()
        .find(|row| row.undone && row.text.contains("Rule two"))
        .unwrap();
    assert!(undone_row.promote_id.is_none(), "{undone_row:?}");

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

#[test]
fn undo_of_an_older_add_keeps_the_rule_added_after_it() {
    let sb = Sandbox::new("undo-older-add");
    let first = sb.add("api#1", "First rule", 1_700_000_000);
    sb.add("api#2", "Second rule", 1_700_000_100);

    sb.undo(&first, 1_700_000_200).unwrap();

    assert_eq!(sb.texts("api"), ["Second rule"]);
    assert_eq!(sb.file("api"), "- Second rule\n");
    assert!(!sb.offers_undo(&first));
}

#[test]
fn undo_of_an_add_keeps_a_line_written_by_hand_since() {
    let sb = Sandbox::new("undo-hand-edit");
    let added = sb.add("api#1", "First rule", 1_700_000_000);
    LearnedRules::replace_text(
        &sb.conn,
        &sb.state_dir,
        "api",
        "- First rule\n- Written by hand\n",
        1_700_000_100,
    )
    .unwrap();

    sb.undo(&added, 1_700_000_200).unwrap();

    assert_eq!(sb.texts("api"), ["Written by hand"]);
    assert_eq!(sb.file("api"), "- Written by hand\n");
}

#[test]
fn undo_of_one_repos_move_keeps_what_another_repo_moved_since() {
    let sb = Sandbox::new("undo-move");
    sb.add("api#1", "Rule of api", 1_700_000_000);
    sb.add("web#1", "Rule of web", 1_700_000_100);
    let api_move = sb.move_to_every_repo("api#2", "Rule of api", 1_700_000_200);
    sb.move_to_every_repo("web#2", "Rule of web", 1_700_000_300);

    sb.undo(&api_move, 1_700_000_400).unwrap();

    assert_eq!(sb.texts(ALL_SCOPE), ["Rule of web"]);
    assert_eq!(sb.texts("api"), ["Rule of api"]);
    assert_eq!(sb.texts("web"), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(LearnedRules::all_path(&sb.state_dir)).unwrap(),
        "- Rule of web\n"
    );
    assert_eq!(sb.file("api"), "- Rule of api\n");
}

#[test]
fn undo_of_a_delete_puts_the_rule_back_in_its_place_beside_the_one_that_took_its_id() {
    let sb = Sandbox::new("undo-delete");
    sb.add("api#1", "First rule", 1_700_000_000);
    sb.add("api#2", "Second rule", 1_700_000_100);
    let deleted = sb.apply(
        "api#3",
        LearnedOp::Delete {
            id: "r2".into(),
            reason: "No longer applies".into(),
        },
        1_700_000_200,
    );
    let third = sb.add("api#4", "Third rule", 1_700_000_300);
    assert_eq!(third.after_repo[1].id, "r2");

    sb.undo(&deleted, 1_700_000_400).unwrap();

    assert_eq!(sb.texts("api"), ["First rule", "Second rule", "Third rule"]);
    let ids: Vec<String> = LearnedRules::read(&sb.conn, "api")
        .unwrap()
        .into_iter()
        .map(|rule| rule.id)
        .collect();
    assert_eq!(ids, ["r1", "r3", "r2"]);
}

#[test]
fn undo_of_a_delete_adds_no_second_copy_of_a_rule_that_came_back_since() {
    let sb = Sandbox::new("undo-delete-same-text");
    sb.add("api#1", "First rule", 1_700_000_000);
    let deleted = sb.apply(
        "api#2",
        LearnedOp::Delete {
            id: "r1".into(),
            reason: "No longer applies".into(),
        },
        1_700_000_100,
    );
    sb.add("api#3", "first RULE", 1_700_000_200);

    sb.undo(&deleted, 1_700_000_300).unwrap();

    assert_eq!(sb.texts("api"), ["first RULE"]);
}

#[test]
fn undo_of_a_rule_rewritten_since_is_refused_until_the_rewrite_is_undone() {
    let sb = Sandbox::new("undo-rewritten");
    let added = sb.add("api#1", "First rule", 1_700_000_000);
    let refined = sb.apply(
        "api#2",
        LearnedOp::Refine {
            id: "r1".into(),
            text: "First rule, except in tests".into(),
        },
        1_700_000_100,
    );

    let refusal = sb.undo(&added, 1_700_000_200).unwrap_err();

    assert_eq!(refusal.line, REWRITTEN_OR_REMOVED_SINCE);
    assert_eq!(sb.texts("api"), ["First rule, except in tests"]);
    assert_eq!(sb.file("api"), "- First rule, except in tests\n");
    assert!(sb.offers_undo(&added));

    sb.undo(&refined, 1_700_000_300).unwrap();
    assert_eq!(sb.texts("api"), ["First rule"]);
    sb.undo(&added, 1_700_000_400).unwrap();
    assert_eq!(sb.texts("api"), Vec::<String>::new());
}

#[test]
fn undo_of_a_refine_puts_the_old_words_back_and_keeps_later_hits_and_rules() {
    let sb = Sandbox::new("undo-refine");
    sb.add("api#1", "First rule", 1_700_000_000);
    let refined = sb.apply(
        "api#2",
        LearnedOp::Refine {
            id: "r1".into(),
            text: "First rule, except in tests".into(),
        },
        1_700_000_100,
    );
    sb.apply(
        "api#3",
        LearnedOp::Repeat {
            id: "r1".into(),
            note: "Said again".into(),
        },
        1_700_000_200,
    );
    sb.add("api#4", "Second rule", 1_700_000_300);

    sb.undo(&refined, 1_700_000_400).unwrap();

    assert_eq!(sb.texts("api"), ["First rule", "Second rule"]);
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap()[0].hits, 2);
}

#[test]
fn undo_of_a_repeat_takes_its_hit_off_and_keeps_the_rule_added_since() {
    let sb = Sandbox::new("undo-repeat");
    sb.add("api#1", "First rule", 1_700_000_000);
    let repeated = sb.apply(
        "api#2",
        LearnedOp::Repeat {
            id: "r1".into(),
            note: "Said again".into(),
        },
        1_700_000_100,
    );
    assert_eq!(repeated.after_repo[0].hits, 2);
    sb.add("api#3", "Second rule", 1_700_000_200);

    sb.undo(&repeated, 1_700_000_300).unwrap();

    assert_eq!(sb.texts("api"), ["First rule", "Second rule"]);
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap()[0].hits, 1);
}

#[test]
fn undo_of_a_merge_is_refused_until_the_delete_of_the_merged_rule_is_undone() {
    let sb = Sandbox::new("undo-merge-deleted");
    sb.add("api#1", "First rule", 1_700_000_000);
    sb.add("api#2", "Second rule", 1_700_000_100);
    let merged = sb.apply(
        "api#3",
        LearnedOp::Merge {
            ids: vec!["r1".into(), "r2".into()],
            text: "Both rules".into(),
        },
        1_700_000_200,
    );
    let deleted = sb.apply(
        "api#4",
        LearnedOp::Delete {
            id: merged.after_repo[0].id.clone(),
            reason: "No longer applies".into(),
        },
        1_700_000_300,
    );

    let refusal = sb.undo(&merged, 1_700_000_400).unwrap_err();

    assert_eq!(refusal.line, REWRITTEN_OR_REMOVED_SINCE);
    assert_eq!(sb.texts("api"), Vec::<String>::new());
    assert!(!LearnedRules::repo_path(&sb.state_dir, "api").exists());
    assert!(sb.offers_undo(&merged));

    sb.undo(&deleted, 1_700_000_500).unwrap();
    sb.undo(&merged, 1_700_000_600).unwrap();
    assert_eq!(sb.texts("api"), ["First rule", "Second rule"]);
}

#[test]
fn undo_of_a_refine_is_refused_when_the_rule_was_reworded_by_hand_since() {
    let sb = Sandbox::new("undo-refine-reworded");
    sb.add("api#1", "First rule", 1_700_000_000);
    let refined = sb.apply(
        "api#2",
        LearnedOp::Refine {
            id: "r1".into(),
            text: "First rule, except in tests".into(),
        },
        1_700_000_100,
    );
    LearnedRules::replace_text(
        &sb.conn,
        &sb.state_dir,
        "api",
        "- Reworded by hand\n",
        1_700_000_200,
    )
    .unwrap();

    let refusal = sb.undo(&refined, 1_700_000_300).unwrap_err();

    assert_eq!(refusal.line, REWRITTEN_OR_REMOVED_SINCE);
    assert_eq!(sb.texts("api"), ["Reworded by hand"]);
    assert_eq!(sb.file("api"), "- Reworded by hand\n");
    assert!(sb.offers_undo(&refined));
}
