use std::sync::mpsc::channel;
use std::time::Duration;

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
