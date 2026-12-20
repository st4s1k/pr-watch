use std::sync::{Arc, Mutex};

use prw_core::session::{ClientError, Kind};
use prw_pr::items::SAID;
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;
use prw_sessions::record::Record;
use prw_store::keep;
use prw_types::prkey::PrKey;
use prw_types::SessionId;

use crate::act::Act;
use crate::settled::{Close, Outcome, Place};
use crate::world::{commented, Mocks, World, KEY, NOW};

fn startable(world: &World, starts: usize) -> Mocks {
    let pr: PrKey = KEY.parse().unwrap();
    let place = world.state_dir.pr_worktree(&pr);
    let clone = world.state_dir.checkouts().join(".repos").join("orders");
    std::fs::create_dir_all(place.join(".git")).unwrap();
    std::fs::create_dir_all(clone.join(".git")).unwrap();
    let live: Arc<Mutex<Vec<SessionId>>> = Arc::new(Mutex::new(
        world
            .sessions()
            .into_iter()
            .filter(|one| one.state != "ended")
            .map(|one| one.id)
            .collect(),
    ));
    let started = Arc::clone(&live);
    let listed = Arc::clone(&live);
    let probed = Arc::clone(&live);
    let mut mocks = Mocks::default();
    mocks.git.expect_rebasing().returning(|_| false);
    mocks.git.expect_rebasing_from().returning(|_| None);
    mocks.git.expect_fetch().returning(|_, _| Ok(()));
    mocks.git.expect_has_commit().returning(|_, _| true);
    mocks
        .git
        .expect_resolve()
        .returning(|_, _| "aaaa111".parse().ok());
    mocks
        .git
        .expect_head()
        .returning(|_| Ok("aaaa111".parse().unwrap()));
    mocks.git.expect_files().returning(|_, _| Ok(Vec::new()));
    mocks.git.expect_detach().returning(|_, _| Ok(()));
    mocks
        .sessions
        .expect_start()
        .times(starts)
        .returning(move |id, _, _, _| {
            started.lock().unwrap().push(id.clone());
            Ok(())
        });
    mocks.sessions.expect_list().returning(move || {
        listed
            .lock()
            .unwrap()
            .iter()
            .map(|id| serde_json::json!({"id": id.as_str()}))
            .collect()
    });
    mocks.sessions.expect_info().returning(move |id| {
        if probed.lock().unwrap().iter().any(|one| one == id) {
            Ok(serde_json::json!({}))
        } else {
            Err(ClientError::NotRunning(id.to_string()))
        }
    });
    mocks
        .sessions
        .expect_screen()
        .returning(|_| Ok(serde_json::json!({})));
    mocks
}

#[test]
fn act_shell_voids_unpushed_session_work_and_restarts_once() {
    let one_comment = Picture {
        teammate_comments: 1,
        ..commented()
    };
    let mut world = World::holding("said-shell", Pr::Fixing, one_comment);
    world.auto_fix();
    let id: SessionId = "fix-1".parse().unwrap();
    let record = Record {
        kind: Kind::Fix,
        pr: KEY.into(),
        host: Some(id.clone()),
        ..Record::new(id)
    };
    Record::claim(&mut world.conn, &record, false).unwrap();
    let diff = world.folder.join("the-fix.diff");
    std::fs::write(&diff, "the fix\n").unwrap();
    let pr: PrKey = KEY.parse().unwrap();
    let state_dir = world.state_dir.clone();
    let empty = Mocks::default();
    Close {
        outcome: Outcome::Fixed,
        why: "renamed",
        reply: Some("Renamed."),
        message: None,
        place: Place::Diff(diff.to_str().unwrap()),
        git: &empty.git,
        words_missing: false,
    }
    .settle(&mut world.ctx(NOW), &state_dir, &pr, "t-1")
    .unwrap();
    world
        .conn
        .write(|tx| tx.exec("UPDATE sessions SET state = 'ended' WHERE id = 'fix-1'", []))
        .unwrap();

    let mocks = startable(&world, 1);
    Act::each(&mut world.ctx(NOW), mocks.fixes(&state_dir)).unwrap();
    assert!(world.sessions().iter().any(|one| one.state != "ended"));
    assert!(keep::Replies::on(&world.conn)
        .written(KEY)
        .unwrap()
        .is_empty());
    assert!(keep::Keep::on(&world.conn)
        .note_get(SAID, &format!("{KEY}/t-1"))
        .unwrap()
        .is_none());
}
