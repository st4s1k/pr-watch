use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use prw_store::keep::Keep;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use super::StateCache;

fn state_dir(name: &str) -> StateDir {
    let dir = std::env::temp_dir().join(format!("prw-statecache-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    drop(store::open(&state_dir.db()).unwrap());
    state_dir
}

fn ask(state_dir: &StateDir, builds: &AtomicUsize, built: Value) -> Value {
    let conn = store::read(&state_dir.db()).unwrap();
    StateCache::get_or_build(state_dir, &conn, || {
        builds.fetch_add(1, Ordering::SeqCst);
        Ok::<_, ()>(built)
    })
    .unwrap()
}

#[test]
fn a_caller_that_comes_while_the_same_state_is_built_waits_for_that_build() {
    let state_dir = state_dir("once");
    let builds = Arc::new(AtomicUsize::new(0));
    let (building, started) = mpsc::sync_channel(1);
    let first = {
        let (state_dir, builds) = (state_dir.clone(), Arc::clone(&builds));
        std::thread::spawn(move || {
            let conn = store::read(&state_dir.db()).unwrap();
            StateCache::get_or_build(&state_dir, &conn, || {
                builds.fetch_add(1, Ordering::SeqCst);
                building.send(()).unwrap();
                std::thread::sleep(Duration::from_millis(200));
                Ok::<_, ()>(json!({"built": "first"}))
            })
            .unwrap()
        })
    };
    started.recv().unwrap();
    let second = ask(&state_dir, &builds, json!({"built": "second"}));
    let first = first.join().unwrap();
    let _ = fs::remove_dir_all(&state_dir);
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    assert_eq!(first, json!({"built": "first"}));
    assert_eq!(second, json!({"built": "first"}));
}

#[test]
fn a_state_built_while_a_commit_landed_is_built_again_for_the_next_caller() {
    let state_dir = state_dir("commit");
    let builds = AtomicUsize::new(0);
    let conn = store::read(&state_dir.db()).unwrap();
    let first = StateCache::get_or_build(&state_dir, &conn, || {
        builds.fetch_add(1, Ordering::SeqCst);
        let writer = store::open(&state_dir.db()).unwrap();
        Keep::on(&writer).serve_put("during", "1").unwrap();
        Ok::<_, ()>(json!({"built": "first"}))
    })
    .unwrap();
    let later = ask(&state_dir, &builds, json!({"built": "later"}));
    let _ = fs::remove_dir_all(&state_dir);
    assert_eq!(first, json!({"built": "first"}));
    assert_eq!(later, json!({"built": "later"}));
    assert_eq!(builds.load(Ordering::SeqCst), 2);
}
