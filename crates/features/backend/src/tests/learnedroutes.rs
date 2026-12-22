use std::fs;
use std::sync::Arc;

use prw_sessions::learned::{LearnedOp, LearnedRules};
use prw_store::applock::AppLock;
use prw_store::store;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::json;

use crate::cards::tests::FakeParts;
use crate::instructroutes::InstructRoutes;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::runtime::AppRuntime;
use prw_types::fresh_dir;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn learned_undo_promote_and_settings_routes_update_db_and_activity() {
    let dir = fresh_dir("prw-learned-routes");
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}).to_string(),
    )
    .unwrap();
    let conn = store::open(&state_dir.db()).unwrap();
    let rev1 = LearnedRules::apply_ops(
        &conn,
        &state_dir,
        &"api#10".parse::<PrKey>().unwrap(),
        &[LearnedOp::Add {
            text: "Keep SQL queries parameterized".into(),
        }],
        1_700_000_000,
    )
    .unwrap()
    .unwrap();
    let rev2 = LearnedRules::apply_ops(
        &conn,
        &state_dir,
        &"api#11".parse::<PrKey>().unwrap(),
        &[
            LearnedOp::Promote {
                id: "r1".into(),
                text: "Keep SQL queries parameterized".into(),
            },
            LearnedOp::Repeat {
                id: "r1".into(),
                note: "Repeated on api#11".into(),
            },
        ],
        1_700_000_100,
    )
    .unwrap()
    .unwrap();
    drop(conn);

    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    let parts: Arc<dyn BackendParts> = Arc::new(FakeParts::new());
    let runtime = AppRuntime::start(state_dir.clone(), parts, lock, None, None)
        .await
        .unwrap();

    let sheet = Reports::activity_typed(&state_dir, &prw_answers::activity::ActivityAsk::default());
    assert_eq!(sheet.kinds.get("learned"), Some(&2));
    assert!(sheet.items[0].repeat);
    assert_eq!(
        sheet.items[0].promote_id.as_deref(),
        Some(rev2.rev_id.as_str())
    );
    assert_eq!(sheet.items[1].rev_id.as_deref(), Some(rev1.rev_id.as_str()));

    let (rt, r1, r2) = (
        Arc::clone(&runtime),
        rev1.rev_id.clone(),
        rev2.rev_id.clone(),
    );
    let (promoted, undone, again) = tokio::task::spawn_blocking(move || {
        let promoted = Reports::learned_promote_typed(&rt, &r2, true);
        let undone = Reports::learned_undo_typed(&rt, &r1);
        let again = Reports::learned_undo_typed(&rt, &r1).unwrap_err();
        (promoted, undone, again)
    })
    .await
    .unwrap();
    assert!(promoted.is_ok(), "{promoted:?}");
    assert!(LearnedRules::all_path(&state_dir).exists());
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(again.kind, prw_answers::refusal::RefusalKind::BadInput);

    let (rt2, rt3) = (Arc::clone(&runtime), Arc::clone(&runtime));
    let (edited, removed) = tokio::task::spawn_blocking(move || {
        let edited = InstructRoutes::edit_learned_typed(&rt2, "api", "- Validate all inputs\n")
            .expect("edit learned");
        let removed = InstructRoutes::remove_learned_typed(&rt3, "api").expect("remove learned");
        (edited, removed)
    })
    .await
    .unwrap();
    assert_eq!(edited.instructions.learned[1].scope, "api");
    assert_eq!(edited.instructions.learned[1].count, 1);
    assert!(!removed
        .instructions
        .learned
        .iter()
        .any(|l| l.scope == "api"));
    assert!(!LearnedRules::repo_path(&state_dir, "api").exists());

    runtime.shutdown("test").await;
    let _ = fs::remove_dir_all(&dir);
}
