#![allow(clippy::disallowed_methods)]
use std::sync::mpsc::{channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use prw_core::process;

use super::Typer;

#[test]
fn a_pushed_job_runs_after_push_returns_and_in_order() {
    let typer = Typer::start();
    let (let_go, held) = channel::<()>();
    let (ran, order) = channel();
    let first = ran.clone();
    typer.push(move || {
        held.recv().unwrap();
        first.send(1).unwrap();
    });
    typer.push(move || ran.send(2).unwrap());

    assert!(order.try_recv().is_err());
    let_go.send(()).unwrap();

    assert_eq!(order.iter().collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn finish_gives_up_on_a_held_job_and_else_runs_every_queued_one() {
    let typer = Typer::start();
    let (let_go, held) = channel::<()>();
    let (ran, order) = channel();
    let first = ran.clone();
    typer.push(move || {
        held.recv().unwrap();
        first.send(1).unwrap();
    });
    typer.push(move || ran.send(2).unwrap());

    assert!(!typer.finish(Duration::ZERO));
    assert_eq!(typer.left(), 2);

    let_go.send(()).unwrap();
    assert!(typer.finish(Duration::from_secs(120)));
    assert_eq!(order.try_iter().collect::<Vec<_>>(), [1, 2]);
    assert_eq!(typer.left(), 0);
}

#[test]
fn two_hundred_keys_arrive_in_order_without_blocking() {
    let typer = Typer::start();
    let (let_go, held) = sync_channel::<()>(1);
    let arrived = Arc::new(Mutex::new(Vec::new()));
    let (done_tx, done_rx) = sync_channel::<()>(1);

    typer.push(move || {
        held.recv().unwrap();
    });

    let started = Instant::now();
    for i in 0..200 {
        let out = Arc::clone(&arrived);
        typer.push(move || {
            out.lock().unwrap().push(i);
        });
    }
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "200 pushes must return without waiting on the worker"
    );

    typer.push(move || {
        done_tx.send(()).unwrap();
    });

    let_go.send(()).unwrap();
    done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(*arrived.lock().unwrap(), (0..200).collect::<Vec<_>>());
    assert!(typer.finish(Duration::from_secs(5)));
}

#[test]
fn finish_does_not_stall_on_mutex_while_push_blocks_on_full_channel() {
    let typer = Arc::new(Typer::start_with_capacity(1));
    let (entered_tx, entered_rx) = sync_channel::<()>(1);
    let (release_tx, release_rx) = sync_channel::<()>(1);
    let (pushing_tx, pushing_rx) = sync_channel::<()>(1);
    let (done_tx, done_rx) = sync_channel::<bool>(1);

    typer.push(move || {
        let _ = entered_tx.send(());
        let _ = release_rx.recv_timeout(Duration::from_secs(5));
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    typer.push(|| {});

    let pusher_typer = Arc::clone(&typer);
    let pusher = std::thread::spawn(move || {
        let _ = pushing_tx.send(());
        pusher_typer.push(|| {});
    });
    pushing_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    std::thread::sleep(Duration::from_millis(50));

    let finisher_typer = Arc::clone(&typer);
    let finisher = std::thread::spawn(move || {
        let _ = done_tx.send(finisher_typer.finish(Duration::from_millis(50)));
    });

    let outcome = done_rx.recv_timeout(Duration::from_millis(500));
    let _ = release_tx.send(());
    let _ = pusher.join();
    let _ = finisher.join();
    assert_eq!(outcome, Ok(false));
}

#[test]
fn a_message_is_typed_also_while_a_running_check_is_ended() {
    let typer = Typer::start();
    let (told, halted) = channel();
    process::halt(true);
    typer.push(move || told.send(process::is_halted()).unwrap());

    assert!(typer.finish(Duration::from_secs(30)));
    process::halt(false);

    assert_eq!(halted.recv(), Ok(false));
}
