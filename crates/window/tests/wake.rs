use eframe::egui::{Context, RawInput, ViewportId, ViewportInfo};
use prw_window::wake::Wake;
use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn waking(send: mpsc::Sender<()>) -> Wake {
    Wake::new(move || {
        let _ = send.send(());
    })
}

#[test]
fn the_wake_comes_after_the_answer() {
    let (woken, wake_came) = mpsc::channel();
    let answer = waking(woken).on_thread(|| 7);
    wake_came.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.try_recv(), Ok(7));
}

#[test]
fn work_that_panics_wakes_after_its_sender_is_gone() {
    let (woken, wake_came) = mpsc::channel();
    let answer = waking(woken).on_thread(|| -> u8 { panic!("the work failed") });
    wake_came.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_wake_made_by_default_wakes_nothing() {
    let answer = Wake::default().on_thread(|| 3);
    assert_eq!(answer.recv_timeout(Duration::from_secs(10)), Ok(3));
}

#[test]
fn a_wake_of_the_window_asks_for_its_root_even_while_a_child_is_drawn() {
    let asked = Arc::new(Mutex::new(Vec::new()));
    let ctx = Context::default();
    ctx.set_request_repaint_callback({
        let asked = Arc::clone(&asked);
        move |info| asked.lock().unwrap().push(info.viewport_id)
    });
    let wake = Wake::of_root(&ctx);
    let child = ViewportId::from_hash_of("the menu-bar panel");
    let mut asked_while_drawn = Vec::new();
    let mut drawn = ctx.run_pass(
        RawInput {
            viewport_id: child,
            viewports: [(child, ViewportInfo::default())].into_iter().collect(),
            ..Default::default()
        },
        |_| {
            asked.lock().unwrap().clear();
            wake.now();
            asked_while_drawn = asked.lock().unwrap().clone();
        },
    );
    drawn.textures_delta.clear();
    assert_eq!(asked_while_drawn, [ViewportId::ROOT]);
}
