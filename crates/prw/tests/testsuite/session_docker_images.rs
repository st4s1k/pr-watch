//! A session's end removes the Docker images its builds left without a name, with the fake docker: unnamed images no
//! container uses go, named ones and used ones stay; Docker missing or failing changes nothing; one log line names
//! the count and the room.
use crate::common;

use common::{wait, World, CONFIG, DOCKER};

const ID: &str = "API-1-orders-121-fix";

/// Starts a session, ends it, and waits until `prw sessions` (run with `env`) has seen it end.
fn session_ends(w: &World, env: &[(&str, &str)]) {
    let folder = w.folder("orders-121");
    let at = folder.to_str().unwrap();
    // the host keeps the env it was started with: its own end prunes with it
    let (args, log) = (w.log("prune-args"), w.log("prune"));
    let mut all = common::tag_env(&args, &log).to_vec();
    all.extend_from_slice(env);
    let flags = [
        "--repo", "orders", "--pr", "121", "--ticket", "API-1", "--folder", at,
    ];
    let mut words = vec!["sessions", "start", "fix", "--json"];
    words.extend_from_slice(&flags);
    assert_eq!(w.run(&all, "", &words).code, 0);
    w.run(&all, "", &["send", ID, "quit"]);
    // `sessions tell` ends the records whose host is gone (it refuses once none holds the PR)
    let gone = || {
        let run = w.run(&all, "", &["sessions", "tell", "orders#121", "hi"]);
        run.err.contains("no session holds")
    };
    assert!(wait(gone), "the session ended");
}

fn images(w: &World, lines: &str) -> std::path::PathBuf {
    let file = w.log("images");
    std::fs::write(&file, lines).unwrap();
    file
}

fn actions(w: &World) -> String {
    std::fs::read_to_string(w.s.state().join("logs").join("actions.log")).unwrap_or_default()
}

#[test]
fn a_session_that_ends_has_its_unnamed_unused_images_removed_and_the_log_says_how_many() {
    let w = World::new(CONFIG);
    let list = images(
        &w,
        "a <none> free\nb orders:build free\nc <none> used\nd <none> free\n",
    );
    let calls = w.log("calls");
    let env = [
        ("FAKE_DOCKER_IMAGES", list.to_str().unwrap()),
        ("FAKE_DOCKER_LOG", calls.to_str().unwrap()),
        ("FAKE_DOCKER_HOST", DOCKER),
    ];
    session_ends(&w, &env);
    assert_eq!(
        std::fs::read_to_string(&list).unwrap(),
        "b orders:build free\nc <none> used"
    );
    let made = std::fs::read_to_string(&calls).unwrap();
    let prunes: Vec<&str> = made
        .lines()
        .filter(|line| line.starts_with("image prune -f"))
        .collect();
    assert_eq!(prunes.len(), 1, "{made}");
    assert!(
        prunes[0].ends_with(&format!("host={DOCKER}")),
        "the session's Docker: {made}"
    );
    let log = actions(&w);
    assert!(
        log.contains("docker: removed 2 unnamed images, 3.0GB freed"),
        "{log}"
    );
}

#[test]
fn no_unnamed_image_to_remove_logs_nothing() {
    let w = World::new(CONFIG);
    let list = images(&w, "b orders:build free\nc <none> used");
    session_ends(&w, &[("FAKE_DOCKER_IMAGES", list.to_str().unwrap())]);
    assert!(!actions(&w).contains("docker:"), "{}", actions(&w));
}

#[test]
fn docker_that_fails_ends_the_session_with_no_error_and_no_line() {
    let w = World::new(CONFIG);
    let list = images(&w, "a <none> free");
    let env = [
        ("FAKE_DOCKER_IMAGES", list.to_str().unwrap()),
        ("FAKE_DOCKER_FAIL", "1"),
    ];
    session_ends(&w, &env);
    assert_eq!(std::fs::read_to_string(&list).unwrap(), "a <none> free");
    assert!(!actions(&w).contains("docker:"), "{}", actions(&w));
}

#[test]
fn no_docker_on_the_path_ends_the_session_all_the_same() {
    let w = World::new(CONFIG);
    w.s.remove("docker");
    session_ends(&w, &[]);
    assert!(!actions(&w).contains("docker:"), "{}", actions(&w));
}
