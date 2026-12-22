use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("prw-fakes-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run_fake(program: &str, words: &[&str], env: &[(&str, &Path)]) -> Output {
    Command::new(program)
        .args(words)
        .env_remove("FAKE_DOCKER_LOG")
        .envs(env.iter().copied())
        .output()
        .unwrap_or_else(|why| panic!("{program} runs: {why}"))
}

fn assert_stopped(run: &Output, file: &Path) {
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success(), "it went on: {said}");
    assert!(said.contains(&file.display().to_string()), "{said}");
}

#[test]
fn a_fake_program_that_cannot_write_its_call_log_stops_and_names_it() {
    let folder = Folder::new("call-log");
    let log = folder.0.join("missing").join("calls.log");
    let sessions = folder.0.join("sessions");
    std::fs::write(&sessions, "").unwrap();
    for (program, name) in [
        (env!("CARGO_BIN_EXE_fake-docker"), "FAKE_DOCKER_LOG"),
        (env!("CARGO_BIN_EXE_fake-tmux"), "FAKE_TMUX_LOG"),
        (env!("CARGO_BIN_EXE_fake-launchctl"), "FAKE_LAUNCHCTL_LOG"),
    ] {
        let env = [("FAKE_TMUX_SESSIONS", sessions.as_path()), (name, &log)];
        assert_stopped(&run_fake(program, &["list"], &env), &log);
    }
}

#[test]
fn fake_docker_stops_on_an_images_file_it_cannot_read() {
    let folder = Folder::new("images");
    let images = folder.0.join("images");
    let run = run_fake(
        env!("CARGO_BIN_EXE_fake-docker"),
        &["image", "prune"],
        &[("FAKE_DOCKER_IMAGES", &images)],
    );
    assert_stopped(&run, &images);
}
