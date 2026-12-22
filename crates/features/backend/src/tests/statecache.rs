use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use prw_cards::PageState;
use prw_store::keep::Keep;
use prw_store::store;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::{Asked, StateCache};
use prw_types::fresh_dir;

fn state_dir(name: &str) -> StateDir {
    let dir = fresh_dir(&format!("prw-statecache-{name}"));
    let state_dir = StateDir::new(&dir);
    drop(store::open(&state_dir.db()).unwrap());
    state_dir
}

fn page(name: &str) -> PageState {
    PageState {
        rest: json!({"built": name}),
        ..PageState::default()
    }
}

fn ask(state_dir: &StateDir, builds: &AtomicUsize, built: PageState) -> PageState {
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
                Ok::<_, ()>(page("first"))
            })
            .unwrap()
        })
    };
    started.recv().unwrap();
    let second = ask(&state_dir, &builds, page("second"));
    let first = first.join().unwrap();
    let _ = fs::remove_dir_all(&state_dir);
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    assert_eq!(first, page("first"));
    assert_eq!(second, page("first"));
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
        Ok::<_, ()>(page("first"))
    })
    .unwrap();
    let later = ask(&state_dir, &builds, page("later"));
    let _ = fs::remove_dir_all(&state_dir);
    assert_eq!(first, page("first"));
    assert_eq!(later, page("later"));
    assert_eq!(builds.load(Ordering::SeqCst), 2);
}

#[test]
fn the_cache_and_a_caller_that_waits_hold_the_one_state_that_was_built() {
    let state_dir = state_dir("one-value");
    let path = state_dir.db();
    let Some(Asked::Build(mark, building)) = StateCache::ask(&path, &state_dir) else {
        panic!("the first caller builds");
    };
    let Some(Asked::Wait(waiting)) = StateCache::ask(&path, &state_dir) else {
        panic!("the second caller waits for that build");
    };
    let built = Arc::new(page("first"));
    StateCache::land(&path, mark, &building, Some(Arc::clone(&built)));
    let waited = waiting.wait().unwrap();
    let Some(Asked::Kept(kept)) = StateCache::ask(&path, &state_dir) else {
        panic!("a later caller gets what the cache kept");
    };
    let _ = fs::remove_dir_all(&state_dir);
    assert!(Arc::ptr_eq(&waited, &built));
    assert!(Arc::ptr_eq(&kept, &built));
}

#[test]
fn a_caller_that_changes_its_answer_changes_no_other_callers_answer() {
    let state_dir = state_dir("own-answer");
    let builds = AtomicUsize::new(0);
    for _ in 0..3 {
        let mut answer = ask(&state_dir, &builds, page("first"));
        assert_eq!(answer, page("first"));
        answer.rest["built"] = json!("changed");
    }
    let _ = fs::remove_dir_all(&state_dir);
    assert_eq!(builds.load(Ordering::SeqCst), 1);
}
