#![allow(clippy::disallowed_methods)]
use super::*;

fn watching() -> Arc<AppWatch> {
    Arc::new(AppWatch {
        keep: true,
        reopen: None,
        held: AtomicUsize::new(0),
        since: Mutex::new(Instant::now()),
        leaving: Mutex::new(None),
    })
}

#[test]
fn no_app_stream_for_59_s_is_not_due_and_60_s_is_due_once() {
    let watch = watching();
    let start = *watch.since.lock().unwrap();
    assert!(!watch.due(start + Duration::from_secs(59)));
    assert!(watch.due(start + Duration::from_secs(60)));
    assert!(!watch.due(start + Duration::from_secs(61)));
}

#[test]
fn an_app_stream_held_is_never_due() {
    let watch = watching();
    let start = *watch.since.lock().unwrap();
    let _hold = watch.hold();
    assert!(!watch.due(start + Duration::from_secs(600)));
}

#[test]
fn an_app_stream_that_comes_back_starts_the_minute_over() {
    let watch = watching();
    *watch.since.lock().unwrap() = Instant::now()
        .checked_sub(Duration::from_secs(120))
        .unwrap();
    drop(watch.hold());
    let now = Instant::now();
    assert!(!watch.due(now + Duration::from_secs(59)));
    assert!(watch.due(now + Duration::from_secs(61)));
}

#[test]
fn gone_waits_for_the_leaving_pid_and_gives_its_window() {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let watch = watching();
    *watch.leaving.lock().unwrap() = Some((child.id(), Window::Shown));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut waiting = Box::pin(watch.gone(Duration::from_secs(10)));
        let early = tokio::time::timeout(Duration::from_millis(300), &mut waiting).await;
        assert!(early.is_err(), "the pid still runs");
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(waiting.await, Some(Window::Shown));
    });
}

#[test]
fn a_word_whose_pid_has_gone_is_taken_once_for_a_swap_serve_did_not_make() {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let watch = watching();
    *watch.leaving.lock().unwrap() = Some((child.id(), Window::Hidden));
    assert_eq!(watch.take_gone(), None, "the pid still runs");
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(watch.take_gone(), Some(Window::Hidden));
    assert_eq!(watch.take_gone(), None);
}
