use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use prw_core::cli::provider::MockProvider;
use prw_pr::picture::{Picture, Thread};
use prw_sessions::learned::{LearnedRules, RUN_NOTE};
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::statedir::StateDir;
use prw_types::CommitSha;

use super::Checker;

struct CheckerSandbox {
    path: PathBuf,
    state_dir: StateDir,
    conn: store::Db,
}

impl CheckerSandbox {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("prw-checker-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        let state_dir = StateDir::new(&path);
        let conn = store::open(&state_dir.db()).unwrap();
        Self {
            path,
            state_dir,
            conn,
        }
    }
}

impl Drop for CheckerSandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn picture(key: &str, thread_id: &str, body: &str) -> Picture {
    let head: CommitSha = "0123456789abcdef0123456789abcdef01234567".parse().unwrap();
    Picture {
        key: key.into(),
        mine: true,
        merged: true,
        head: Some(head),
        resolved_threads: vec![Thread {
            id: thread_id.into(),
            by: "alice".into(),
            path: "src/lib.rs".into(),
            body: body.into(),
            author_association: "MEMBER".into(),
            bot: false,
            ..Thread::default()
        }],
        ..Picture::default()
    }
}

#[test]
fn leases_per_repo_and_runs_same_repo_prs_sequentially() {
    let sb = CheckerSandbox::new("seq");
    let pics = vec![
        picture("api#2", "t2", "Always close DB rows"),
        picture("api#1", "t1", "Always validate inputs"),
        picture("web#1", "t3", "Escape user strings"),
    ];

    assert!(Keep::on(&sb.conn)
        .note_lease(RUN_NOTE, "web", 1_700_000_000, 300)
        .unwrap());
    let leased = Checker::lease_learned_batches(&sb.conn, &pics, 1_700_000_010);
    let leased_prs: Vec<String> = leased.iter().map(|b| b.pr.to_string()).collect();
    assert_eq!(leased_prs, ["api#1", "api#2"]);

    let prompts: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&prompts);
    let mut provider = MockProvider::new();
    provider.expect_turn().times(2).returning(move |turn| {
        captured.lock().unwrap().push(turn.prompt.to_string());
        if turn.prompt.contains("Always validate inputs") {
            Ok(r#"{"ops":[{"op":"add","text":"Validate inputs early"}]}"#.into())
        } else {
            Ok(r#"{"ops":[{"op":"add","text":"Close DB rows on exit"}]}"#.into())
        }
    });

    Checker::run_learned_batches_on(&sb.state_dir, &sb.conn, &provider, &leased, 1_700_000_020);

    let seen = prompts.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert!(!seen[0].contains("Validate inputs early"));
    assert!(seen[1].contains("[r1] Validate inputs early"));

    assert!(Keep::on(&sb.conn)
        .note_get(RUN_NOTE, "api")
        .unwrap()
        .is_none());
    assert!(Keep::on(&sb.conn)
        .note_get(RUN_NOTE, "web")
        .unwrap()
        .is_some());
    assert_eq!(LearnedRules::read(&sb.conn, "api").unwrap().len(), 2);
}
