#![cfg(unix)]

use std::time::Duration;

use prw_adapters::programs::HostPrograms;
use prw_core::process::Failed;
use prw_core::programs::Programs;

#[test]
fn a_check_command_runs_in_its_folder_and_gives_its_exit_and_output() {
    let s = testkit::Sandbox::new("");
    let folder = s.root().join("checked-here");
    std::fs::create_dir_all(&folder).expect("a folder");
    let limit = Duration::from_secs(60);
    let (passed, output) = HostPrograms
        .run_check(&folder, "pwd; exit 3", limit)
        .expect("it ran");
    assert!(!passed);
    assert!(output.trim().ends_with("checked-here"), "{output}");
    let (passed, _) = HostPrograms
        .run_check(&folder, "true", limit)
        .expect("it ran");
    assert!(passed);
}

#[cfg(target_os = "macos")]
#[test]
fn an_unsigned_app_has_no_team_and_its_signature_is_the_problem() {
    use prw_core::programs::SignatureFault;

    let s = testkit::Sandbox::new("");
    let app = s.root().join("Unsigned.app");
    std::fs::create_dir_all(app.join("Contents")).expect("a folder");
    assert_eq!(HostPrograms.team_of(&app), None);
    assert!(matches!(
        HostPrograms.verify_signature(&app),
        Err(SignatureFault::Unverified(Some(_)))
    ));
}

fn faked(fake: &str, name: &str) -> testkit::Sandbox {
    let s = testkit::Sandbox::answering(&serde_json::json!([]));
    s.install(fake, name);
    s
}

fn calls(s: &testkit::Sandbox, log: &str) -> Vec<String> {
    std::fs::read_to_string(s.root().join(log))
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn tmux_is_asked_on_pr_watchs_own_server_and_says_when_none_runs() {
    let s = faked("fake-tmux", "tmux");
    std::env::set_var("FAKE_TMUX_LOG", s.root().join("tmux.log"));
    std::env::set_var("FAKE_TMUX_SESSIONS", s.root().join("tmux-sessions"));
    let list = ["list-sessions".to_string()];
    assert!(HostPrograms.tmux(&list).is_err());

    std::fs::write(s.root().join("tmux-sessions"), "review-1\tdone\n").expect("a session");
    assert_eq!(HostPrograms.tmux(&list).expect("a list").trim(), "review-1");
    assert_eq!(
        calls(&s, "tmux.log").last().map(String::as_str),
        Some(r#"["-L","pr-watch","list-sessions"]"#)
    );
}

#[test]
fn a_bootout_names_its_target_and_says_an_agent_that_is_not_loaded() {
    let s = faked("fake-launchctl", "launchctl");
    std::env::set_var("FAKE_LAUNCHCTL_LOG", s.root().join("launchctl.log"));
    std::env::set_var("FAKE_LAUNCHCTL_LOADED", s.root().join("loaded"));
    std::fs::write(s.root().join("loaded"), "").expect("loaded");

    HostPrograms
        .launchctl_bootout("gui/7/local.pr-watch")
        .expect("booted out");
    let again = HostPrograms.launchctl_bootout("gui/7/local.pr-watch");

    assert!(
        matches!(&again, Err(Failed::Said(said)) if said.contains("No such process")),
        "{again:?}"
    );
    assert_eq!(
        calls(&s, "launchctl.log")[0],
        r#"["bootout","gui/7/local.pr-watch"]"#
    );
}

#[test]
fn the_device_sign_in_is_gh_auth_login_for_its_host() {
    let s = testkit::Sandbox::answering(&serde_json::json!([
        {"args": ["auth", "login"], "stdout": ""}
    ]));

    let child = HostPrograms.gh_login("git.x.com").expect("gh starts");
    child.wait_with_output().expect("gh ends");

    assert_eq!(
        s.gh_seen(),
        ["auth login --hostname git.x.com --web --git-protocol https --scopes repo,read:org"]
    );
}

#[test]
fn a_prune_removes_the_unnamed_unused_images_with_the_env_it_is_given() {
    let s = faked("fake-docker", "docker");
    let images = s.root().join("images");
    std::fs::write(
        &images,
        "a <none> free\nb orders:build free\nc <none> used\nd <none> free\n",
    )
    .expect("the images");
    std::env::set_var("FAKE_DOCKER_IMAGES", &images);
    std::env::set_var("FAKE_DOCKER_LOG", s.root().join("docker.log"));
    let env = [("DOCKER_HOST".to_string(), "unix:///own.sock".to_string())];

    let said = HostPrograms.docker_prune(&env).expect("pruned");

    assert_eq!(
        std::fs::read_to_string(&images).expect("the images"),
        "b orders:build free\nc <none> used"
    );
    assert!(said.contains("Total reclaimed space:"), "{said}");
    assert_eq!(
        calls(&s, "docker.log"),
        ["image prune -f host=unix:///own.sock"]
    );
}

#[test]
fn a_docker_that_fails_is_an_error() {
    let _s = faked("fake-docker", "docker");
    std::env::set_var("FAKE_DOCKER_FAIL", "1");
    assert!(HostPrograms.docker_prune(&[]).is_err());
}

#[test]
fn prw_runs_this_program_again_with_the_words_it_is_given() {
    let words = |args: &[&str]| {
        let args: Vec<String> = args.iter().map(ToString::to_string).collect();
        HostPrograms
            .prw(&args)
            .expect("started")
            .wait()
            .expect("ended")
            .success()
    };
    assert!(words(&["--list"]));
    assert!(!words(&["--no-such-word"]));
}

#[test]
fn ps_lists_the_current_process() {
    let pid = std::process::id().to_string();
    let args = [
        "-p".to_string(),
        pid.clone(),
        "-o".to_string(),
        "pid=".to_string(),
    ];
    let out = HostPrograms.ps(&args).expect("ps runs");
    assert_eq!(out.trim(), pid);
}
