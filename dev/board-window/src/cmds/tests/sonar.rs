use super::*;
use std::cell::{Cell, RefCell};

struct Env {
    docker: bool,
    oom: bool,
}

struct Made {
    env: Env,
    container: Option<bool>,
    starts: bool,
    up_at_start: bool,
    after: Option<u32>,
    started: Cell<bool>,
    waits: Cell<u32>,
    calls: RefCell<Vec<&'static str>>,
}

fn made() -> Made {
    Made {
        env: Env {
            docker: true,
            oom: false,
        },
        container: Some(false),
        starts: true,
        up_at_start: false,
        after: Some(0),
        started: Cell::new(false),
        waits: Cell::new(0),
        calls: RefCell::new(vec![]),
    }
}

impl Up for Made {
    fn docker_up(&self) -> bool {
        self.env.docker
    }
    fn status_up(&self) -> bool {
        self.up_at_start
            || ((self.container == Some(true) || self.started.get())
                && self.after.is_some_and(|a| self.waits.get() >= a))
    }
    fn running(&self) -> Option<bool> {
        self.container
    }
    fn start(&self) -> bool {
        self.calls.borrow_mut().push("start");
        self.started.set(self.starts);
        self.starts
    }
    fn used(&self) {
        self.calls.borrow_mut().push("used");
    }
    fn killed(&self) -> bool {
        self.env.oom
    }
    fn sleep(&self, _: u64) {
        self.waits.set(self.waits.get() + 1);
    }
}

#[test]
fn a_stopped_container_is_started_and_waited_for() {
    let w = Made {
        after: Some(1),
        ..made()
    };
    assert!(up(&w, 2, 1).unwrap());
    assert_eq!(*w.calls.borrow(), ["used", "start"]);
    assert_eq!(w.waits.get(), 1);
}

#[test]
fn a_killed_container_that_never_comes_up_says_docker_memory() {
    let w = Made {
        after: None,
        env: Env {
            oom: true,
            ..made().env
        },
        ..made()
    };
    assert_eq!(
        up(&w, 2, 1).unwrap_err().to_string(),
        "Docker memory: SonarQube was killed for lack of memory"
    );
}

#[test]
fn a_server_already_up_gets_no_start() {
    let w = Made {
        up_at_start: true,
        ..made()
    };
    assert!(!up(&w, 2, 1).unwrap());
    assert_eq!(*w.calls.borrow(), ["used"]);
}

#[test]
fn a_running_container_that_is_not_up_yet_is_waited_for_not_started() {
    let w = Made {
        container: Some(true),
        after: Some(1),
        ..made()
    };
    assert!(!up(&w, 2, 1).unwrap());
    assert_eq!(*w.calls.borrow(), ["used"]);
}

#[test]
fn no_container_a_failed_start_docker_down_and_never_up_each_say_their_line() {
    assert_eq!(
        up(
            &Made {
                container: None,
                ..made()
            },
            2,
            1
        )
        .unwrap_err()
        .to_string(),
        "no SonarQube container"
    );
    assert_eq!(
        up(
            &Made {
                starts: false,
                ..made()
            },
            2,
            1
        )
        .unwrap_err()
        .to_string(),
        "SonarQube container did not start"
    );
    assert_eq!(
        up(
            &Made {
                env: Env {
                    docker: false,
                    ..made().env
                },
                ..made()
            },
            2,
            1
        )
        .unwrap_err()
        .to_string(),
        "Docker not running"
    );
    assert_eq!(
        up(
            &Made {
                after: None,
                ..made()
            },
            180,
            60
        )
        .unwrap_err()
        .to_string(),
        "SonarQube not up after 3 min"
    );
}

#[test]
fn up_writes_the_stamp_each_call() {
    let w = Made {
        up_at_start: true,
        ..made()
    };
    up(&w, 2, 1).unwrap();
    assert_eq!(*w.calls.borrow(), ["used"]);
}

#[test]
fn a_hung_docker_call_ends_at_its_limit() {
    let started = std::time::Instant::now();
    let ended = bounded(Command::new("sleep").arg("30"), Duration::from_millis(300));
    assert!(ended.timed_out);
    assert!(started.elapsed() < Duration::from_secs(10));
}
