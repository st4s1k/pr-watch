use prw_dev::cmds::limited::{bounded, run, Ended};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

fn sh(script: &str) -> Command {
    let mut cmd = Command::new("/bin/sh");
    cmd.args(["-c", script]).stdin(Stdio::null());
    cmd
}

fn kill(child: &mut Child) {
    let _ = child.kill();
}

#[test]
fn a_command_that_ends_gives_its_status_and_all_it_said() {
    let ended = run(
        &mut sh("echo out; echo err >&2; exit 7"),
        Duration::from_secs(30),
        &|| false,
        &mut kill,
    );
    assert_eq!(
        (
            ended.status,
            ended.timed_out,
            ended.stopped,
            ended.log.as_str()
        ),
        (7, false, false, "out\nerr\n")
    );
    let none = run(
        &mut Command::new("/no/such/program"),
        Duration::from_secs(30),
        &|| false,
        &mut kill,
    );
    assert_eq!((none.status, none.log.is_empty()), (1, false));
}

#[test]
fn past_its_limit_or_at_a_stop_it_is_ended_the_caller_s_way() {
    let mut ends = 0;
    let slow = run(
        &mut sh("exec sleep 30"),
        Duration::from_millis(100),
        &|| false,
        &mut |child| {
            ends += 1;
            kill(child);
        },
    );
    assert_eq!(
        (slow.status, slow.timed_out, slow.stopped, ends),
        (-libc::SIGKILL, true, false, 1)
    );
    let stopped = run(
        &mut sh("exec sleep 30"),
        Duration::from_secs(30),
        &|| true,
        &mut kill,
    );
    assert_eq!((stopped.timed_out, stopped.stopped), (false, true));
}

#[test]
fn a_hung_command_ends_at_its_limit() {
    let started = std::time::Instant::now();
    let ended = bounded(Command::new("sleep").arg("30"), Duration::from_millis(300));
    assert!(ended.timed_out);
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn the_last_line_is_the_last_one_with_words() {
    let said = |log: &str| Ended {
        status: 1,
        timed_out: false,
        stopped: false,
        log: log.into(),
    };
    assert_eq!(said("one\n  two \n\n").last_line(), "two");
    assert_eq!(said("\n").last_line(), "no word");
}
