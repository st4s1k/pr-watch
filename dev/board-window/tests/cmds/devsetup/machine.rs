use prw_dev::cmds::devsetup::machine::{Machine, SONAR_RUN};
use prw_dev::cmds::devsetup::Setup;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

fn fake_setup() -> Setup {
    Setup {
        t: PathBuf::new(),
        repo: PathBuf::new(),
        work: PathBuf::new(),
        ran_before: false,
        missing: Vec::new(),
    }
}

fn write_docker_stub(dir: &std::path::Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(&path, perms).unwrap();
    path
}

#[test]
fn the_host_of_each_kind_of_address() {
    assert_eq!(Machine::host_of("https://github.com/a/b.git"), "github.com");
    assert_eq!(
        Machine::host_of("https://user@git.example.com/a/b"),
        "git.example.com"
    );
    assert_eq!(Machine::host_of("git@github.com:a/b.git"), "github.com");
    assert_eq!(Machine::host_of("ssh://git@host.io:22/a/b"), "host.io");
}

#[test]
fn sonar_missing_server_text_binds_to_localhost() {
    assert!(SONAR_RUN.contains("-p 127.0.0.1:9000:9000"));
    assert!(!SONAR_RUN.contains("-p 9000:9000"));
}

#[test]
fn sonar_port_check_warns_when_exposed_and_is_silent_on_localhost() {
    let dir = std::env::temp_dir().join(format!("prw-sonar-port-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let exposed = write_docker_stub(&dir, "docker-exposed", "echo '0.0.0.0:9000'");
    let mut s = fake_setup();
    Machine::check_sonar_port(&mut s, &exposed);
    assert!(
        s.missing
            .iter()
            .any(|line| line.contains("-p 127.0.0.1:9000:9000")),
        "expected recreate line with 127.0.0.1 form, got {:?}",
        s.missing
    );

    let local = write_docker_stub(&dir, "docker-local", "echo '127.0.0.1:9000'");
    let mut s = fake_setup();
    Machine::check_sonar_port(&mut s, &local);
    assert!(
        s.missing.is_empty(),
        "expected no recreate line for localhost binding, got {:?}",
        s.missing
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dev_tools_doc_has_no_bare_sonar_port() {
    let doc_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/development/dev-tools.md");
    let doc = fs::read_to_string(doc_path).unwrap();
    assert!(!doc.contains("-p 9000:9000"));
    assert!(doc.contains("-p 127.0.0.1:9000:9000"));
}
