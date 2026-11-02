//! `prw serve` runs once per settings folder: a second start prints the running one's address (the app takes it) and,
//! from a terminal, opens its page.
use crate::common;

use std::fs;

use common::server::Server;
use common::PRW;
use testkit::Sandbox;

#[test]
fn a_second_serve_started_by_the_app_hands_it_the_running_ones_address() {
    // the maintainer, 2026-10-31: the menu-bar panel stayed on "Starting…" and the page opened in the browser: the app
    // started prw serve again, the second one opened a tab and ended, and the app never learnt the address
    let s = Sandbox::new(PRW);
    let first = Server::start(&s, &[]);
    let log = s.root().join("opened.log");
    let second = s.prw_with(&[("PRW_OPEN_LOG", log.to_str().unwrap())], "", &["serve"]);
    assert_eq!(second.code, 0, "{}{}", second.out, second.err);
    let address = format!("http://127.0.0.1:{}/?t={}", first.port, first.token);
    assert_eq!(
        second.out.lines().next(),
        Some(address.as_str()),
        "{}",
        second.out
    );
    assert!(!log.exists(), "a pipe, not a terminal: no browser tab");
    assert_eq!(
        first.get("/fonts/ubuntu-sans-latin-variable.woff2").code,
        200
    );
}

#[test]
fn a_serve_on_another_folder_runs() {
    let s = Sandbox::new(PRW);
    let first = Server::start(&s, &[]);
    let other = s.root().join("other-settings");
    fs::create_dir_all(&other).unwrap();
    let second = Server::start(&s, &[("PRW_STATE_DIR", other.to_str().unwrap())]);
    assert_ne!(first.port, second.port);
}

#[test]
fn a_stale_lock_does_not_block_a_start() {
    let s = Sandbox::new(PRW);
    fs::create_dir_all(s.state()).unwrap();
    fs::write(s.state().join("serve.lock"), "99999999\n").unwrap();
    let server = Server::start(&s, &[]);
    assert!(server.port > 0);
}
