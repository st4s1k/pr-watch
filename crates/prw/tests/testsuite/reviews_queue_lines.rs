//! The lines the queue and the running review show, end to end: `prw` run as a program with the fake gh and the fake claude.
//! A PR that waited long for a worker says since when; a running pass says when its time limit would stop it.
use crate::common;

use common::reviewsworld::{check, github, CONFIG, T1};
use common::World;

use crate::common::reviewsworld::{card, running, serve, status};

const MIN_16: &str = "2026-11-02T10:16:00Z";

#[test]
fn a_pr_that_waited_long_says_since_when_and_a_running_pass_says_when_its_limit_stops_it() {
    let w = World::new(CONFIG);
    github(&w);
    check(&w, T1);
    assert_eq!(running(&w), ["orders-201-review"], "one worker: 202 waits");
    check(&w, MIN_16);
    let server = serve(&w, MIN_16);
    let state = status(&server);
    server.stop();
    let waiting = &card(&state, 202)["queued"];
    assert_eq!(waiting["waitingSince"], "2026-11-02T10:00:00Z", "{waiting}");
    assert_eq!(waiting["waitsForWorker"], true, "{waiting}");
    // 30 minutes after it began (the time limit's default)
    let running = &card(&state, 201)["background"];
    assert_eq!(running["endsAt"], "2026-11-02T10:30:00Z", "{running}");
    // a PR that did not wait long says nothing of it
    assert!(card(&state, 204)["queued"]["retried"].is_null());
}
