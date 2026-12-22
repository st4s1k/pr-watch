use std::cell::Cell;

use std::path::PathBuf;

fn fresh_dir(stem: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{stem}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

use super::*;

struct Waited {
    reply: Reply,
    said: Vec<String>,
    took: Duration,
}

fn an_app_that_stops_after(stop: Duration) -> Waited {
    wait_with(|waited| Ok(waited < stop))
}

fn wait_with(is_running: impl Fn(Duration) -> Result<bool, Failure>) -> Waited {
    let waited = Cell::new(Duration::ZERO);
    let mut said = Vec::new();
    let reply = AppClient::wait_stopped(
        || is_running(waited.get()),
        |poll| waited.set(waited.get() + poll),
        |line| said.push(line.to_string()),
    );
    Waited {
        reply,
        said,
        took: waited.get(),
    }
}

#[test]
fn quit_waits_for_a_stop_that_takes_12_s() {
    let quit = an_app_that_stops_after(Duration::from_secs(12));

    assert_eq!(quit.reply, Ok("PR Watch stopped\n".into()));
}

#[test]
fn a_quit_that_waits_longer_than_5_s_says_once_what_it_waits_for() {
    let quit = an_app_that_stops_after(Duration::from_secs(12));

    let [line] = &quit.said[..] else {
        panic!("said once: {:?}", quit.said);
    };
    assert!(line.contains("the running check"), "{line}");
}

#[test]
fn a_quit_that_ends_within_5_s_says_only_that_it_stopped() {
    let quit = an_app_that_stops_after(Duration::from_secs(5));

    assert_eq!(quit.reply, Ok("PR Watch stopped\n".into()));
    assert_eq!(quit.said, Vec::<String>::new());
}

#[test]
fn quit_gives_up_on_an_app_that_never_stops() {
    let quit = wait_with(|_| Ok(true));

    assert_eq!(quit.reply, Err(usage("PR Watch did not stop within 30 s")));
    assert_eq!(quit.took, Duration::from_secs(30));
}

#[test]
fn a_lock_that_cannot_be_read_during_the_wait_ends_quit_at_once_with_the_reason() {
    let quit = wait_with(|waited| {
        if waited < Duration::from_secs(1) {
            Ok(true)
        } else {
            Err(usage("app lock open failed: denied"))
        }
    });

    assert_eq!(quit.reply, Err(usage("app lock open failed: denied")));
    assert_eq!(quit.took, Duration::from_secs(1));
}

#[test]
fn quit_of_an_app_that_does_not_run_says_so() {
    let state_dir = StateDir::new(fresh_dir("prw-quit-not-running"));

    let quit = AppClient::of(&state_dir).quit();

    assert_eq!(quit, Ok("PR Watch is not running\n".into()));
}

#[test]
fn quit_waits_for_an_app_that_still_types_a_chat_message() {
    let state_dir = StateDir::new(fresh_dir("prw-quit-draining"));
    let lock = AppLock::acquire(&state_dir, false).unwrap().unwrap();
    drop(Store::open_app(&state_dir).unwrap());
    let app_dir = state_dir.clone();
    let app = std::thread::spawn(move || {
        let db = Store::open_app(&app_dir).unwrap();
        let asks = Asks::on(&db);
        let quit = loop {
            if let Some(ask) = asks.list().unwrap().pop() {
                break ask;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert_eq!(quit.kind, Ask::Quit);
        let answer = json!({"ok": true, "draining": true});
        asks.finish_ask(quit.id, true, &answer, &clock::stamp(clock::now()))
            .unwrap();
        std::thread::sleep(Duration::from_secs(3));
        drop(lock);
    });

    let quit = AppClient::of(&state_dir).quit();
    let still_runs = AppLock::is_running(&state_dir);

    app.join().unwrap();
    assert_eq!(quit, Ok("PR Watch stopped\n".into()));
    assert_eq!(still_runs, Ok(false));
}
