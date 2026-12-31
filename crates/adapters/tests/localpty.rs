#![allow(unsafe_code)]
#![cfg(unix)]

use prw_adapters::session::localpty::LocalPty;
use prw_adapters::session::LocalSize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn wait_until(timeout: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    cond()
}

fn sh_cmd(script: &str) -> portable_pty::CommandBuilder {
    let mut cmd = portable_pty::CommandBuilder::new("/bin/sh");
    cmd.arg("-c");
    cmd.arg(script);
    cmd
}

#[test]
fn spawn_write_and_read_output() {
    let pty = LocalPty::new();
    let wakes = Arc::new(AtomicUsize::new(0));
    let w = Arc::clone(&wakes);
    let id = pty
        .spawn_command(
            sh_cmd("IFS= read -r line; printf 'got:%s\\n' \"$line\""),
            LocalSize::new(60, 10),
            Arc::new(move || {
                w.fetch_add(1, Ordering::SeqCst);
            }),
        )
        .expect("spawn shell");
    pty.write(id, b"hello-pty\n".to_vec()).expect("write");
    assert!(wait_until(Duration::from_secs(3), || {
        pty.snapshot(id).is_some_and(|s| {
            s.screen
                .plain_lines()
                .iter()
                .any(|l| l.contains("got:hello-pty"))
        })
    }));
    assert!(wakes.load(Ordering::SeqCst) > 0);
    pty.close(id);
    assert!(pty.snapshot(id).is_none());
}

#[test]
fn resize_updates_snapshot_size() {
    let pty = LocalPty::new();
    let id = pty
        .spawn_command(sh_cmd("sleep 5"), LocalSize::new(40, 10), Arc::new(|| {}))
        .expect("spawn");
    pty.resize(id, LocalSize::new(90, 30)).expect("resize");
    let snap = pty.snapshot(id).expect("snapshot");
    assert_eq!(snap.screen.size, LocalSize::new(90, 30));
    pty.close(id);
}

#[test]
fn clear_empties_snapshot_lines() {
    let pty = LocalPty::new();
    let id = pty
        .spawn_command(
            sh_cmd("printf 'before-clear\\n'; sleep 5"),
            LocalSize::new(60, 10),
            Arc::new(|| {}),
        )
        .expect("spawn");
    assert!(wait_until(Duration::from_secs(3), || {
        pty.snapshot(id).is_some_and(|s| {
            s.screen
                .plain_lines()
                .iter()
                .any(|l| l.contains("before-clear"))
        })
    }));
    pty.clear(id).expect("clear");
    let snap = pty.snapshot(id).expect("snapshot");
    assert!(snap
        .screen
        .plain_lines()
        .iter()
        .all(|l| !l.contains("before-clear")));
    pty.close(id);
}

#[test]
fn exit_captures_exit_code() {
    let pty = LocalPty::new();
    let id = pty
        .spawn_command(sh_cmd("exit 7"), LocalSize::new(40, 10), Arc::new(|| {}))
        .expect("spawn");
    assert!(wait_until(Duration::from_secs(3), || {
        pty.snapshot(id).is_some_and(|s| s.exited == Some(7))
    }));
    pty.close(id);
}

#[test]
fn close_and_drop_terminate_running_child_promptly() {
    let pty = LocalPty::new();
    let id = pty
        .spawn_command(sh_cmd("sleep 60"), LocalSize::new(40, 10), Arc::new(|| {}))
        .expect("spawn");
    let start = Instant::now();
    pty.close(id);
    assert!(pty.snapshot(id).is_none());
    assert!(start.elapsed() < Duration::from_secs(2));

    let id2 = pty
        .spawn_command(sh_cmd("sleep 60"), LocalSize::new(40, 10), Arc::new(|| {}))
        .expect("spawn 2");
    assert!(pty.snapshot(id2).is_some());
    let drop_start = Instant::now();
    drop(pty);
    assert!(drop_start.elapsed() < Duration::from_secs(2));
}

#[test]
fn close_does_not_hang_when_detached_grandchild_holds_pty_open() {
    let pty = LocalPty::new();
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("localpty-setsid");
    std::fs::create_dir_all(&dir).unwrap();
    let pid_file = dir.join("grandchild.pid");
    let _ = std::fs::remove_file(&pid_file);
    let script = format!(
        "/usr/bin/perl -MPOSIX=setsid -e 'my $p=fork; die unless defined $p; if($p==0){{setsid(); open my $f, q(>), shift; print $f $$; close $f; sleep 10; exit 0}} exit 0' '{}' && sleep 10",
        pid_file.display()
    );
    let id = pty
        .spawn_command(sh_cmd(&script), LocalSize::new(40, 10), Arc::new(|| {}))
        .expect("spawn");
    assert!(wait_until(Duration::from_secs(3), || {
        std::fs::read_to_string(&pid_file).is_ok_and(|s| !s.trim().is_empty())
    }));
    let grandchild_pid: i32 = std::fs::read_to_string(&pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();

    let close_start = Instant::now();
    pty.close(id);
    let elapsed = close_start.elapsed();

    unsafe {
        libc::kill(grandchild_pid, libc::SIGKILL);
    }
    let _ = std::fs::remove_file(&pid_file);

    assert!(
        elapsed < Duration::from_millis(500),
        "pty.close took {elapsed:?}"
    );
    assert!(pty.snapshot(id).is_none());
}

#[test]
fn snapshot_since_skips_unchanged_version_and_updates_on_change() {
    let pty = LocalPty::new();
    let id = pty
        .spawn_command(
            sh_cmd("printf 'hello\\n'; sleep 5"),
            LocalSize::new(40, 10),
            Arc::new(|| {}),
        )
        .expect("spawn");
    assert!(wait_until(Duration::from_secs(3), || {
        pty.snapshot(id)
            .is_some_and(|s| s.screen.plain_lines().iter().any(|l| l.contains("hello")))
    }));
    let snap = pty.snapshot(id).expect("snapshot");
    assert!(pty.snapshot_since(id, Some(snap.screen.version)).is_none());
    pty.clear(id).expect("clear");
    let updated = pty
        .snapshot_since(id, Some(snap.screen.version))
        .expect("updated snapshot");
    assert!(updated.screen.version > snap.screen.version);
    pty.close(id);
}
