//! `prw serve` runs once per settings folder: a second start opens the running one's page and says so.
mod common;

use std::fs;

use common::server::Server;
use common::PRW;
use testkit::Sandbox;

const SAID: &str = "PR Watch is already running: opened it.";

#[test]
fn a_second_serve_on_the_same_folder_opens_the_running_one() {
    let s = Sandbox::new(PRW);
    let first = Server::start(&s, &[]);
    let log = s.root().join("opened.log");
    let second = s.prw_with(&[("PRW_OPEN_LOG", log.to_str().unwrap())], "", &["serve"]);
    assert_eq!(second.code, 0, "{}{}", second.out, second.err);
    assert!(second.out.contains(SAID), "{}", second.out);
    let opened = fs::read_to_string(&log).expect("the running page was opened");
    assert!(
        opened.contains(&format!("127.0.0.1:{}/?t={}", first.port, first.token)),
        "{opened}"
    );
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
