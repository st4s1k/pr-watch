// The ship lock (src/ship/hold.rs, the twin of runner/ts/hold.ts): a real lock folder in a temp folder, a made-up world around
// it. A free lock is taken with its pid and note, a dead holder's too, a live holder is waited for and said once, and none is taken
// while stopping now; who a lock names for each lane. They were the lock's tests of runner/ts/tests/waits.test.mjs.
use prw_dev::ship::hold::{LockWorld, Step, LOOK};
use prw_dev::ship::lane::Lane;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};

/// When the lock folder last changed, "HH:MM", this Mac's time
fn since(lock: &Path) -> String {
    let at = jiff::Timestamp::try_from(fs::metadata(lock).unwrap().modified().unwrap()).unwrap();
    at.to_zoned(jiff::tz::TimeZone::system())
        .strftime("%H:%M")
        .to_string()
}

const QUEUE_CHANGE: Step = Step {
    who: "the runner",
    what: "queue change",
    next: "pushes the queue change",
};

/// state/.ship.lock in a temp folder of this test's own, not made yet
fn lock_at(name: &str) -> PathBuf {
    let state = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("shiplock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    state.join(".ship.lock")
}

/// The lock held by `pid` for `note`
fn held(lock: &Path, pid: &str, note: &str) {
    fs::create_dir(lock).unwrap();
    fs::write(lock.join("for"), format!("{note}\n")).unwrap();
    fs::write(lock.join("pid"), format!("{pid}\n")).unwrap();
}

fn text(lock: &Path, name: &str) -> String {
    fs::read_to_string(lock.join(name)).unwrap_or_default()
}

/// The lock taken for pid 77 by `step`: what was said and each sleep. `alive`: the pids that run; `slept`: called at each sleep
/// with how many there were; `stopped`: state/STOPPED's text at each look, by how many sleeps there were
fn take(
    lock: &Path,
    step: &Step,
    alive: &[&str],
    slept: &dyn Fn(usize),
    stopped: &dyn Fn(usize) -> String,
) -> (Vec<String>, Vec<u64>) {
    let said = RefCell::new(vec![]);
    let sleeps = RefCell::new(vec![]);
    let w = LockWorld {
        stopped: &|| stopped(sleeps.borrow().len()),
        alive: &|pid| alive.contains(&pid),
        sleep: &|seconds| {
            sleeps.borrow_mut().push(seconds);
            slept(sleeps.borrow().len());
        },
        say: &|line| said.borrow_mut().push(line.to_string()),
    };
    w.hold(lock, "77", step);
    (said.into_inner(), sleeps.into_inner())
}

#[test]
fn a_free_lock_is_taken_with_its_pid_and_its_note() {
    let lock = lock_at("free");
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &[], &|_| {}, &|_| String::new());
    assert_eq!(
        (text(&lock, "pid").as_str(), text(&lock, "for").as_str()),
        ("77\n", "the runner: queue change\n")
    );
    assert!(said.is_empty() && slept.is_empty(), "{said:?} {slept:?}");
}

#[test]
fn a_dead_holders_lock_is_taken() {
    let lock = lock_at("dead");
    held(&lock, "41", "the bug runner: release v1.154.3");
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &[], &|_| {}, &|_| String::new());
    assert_eq!(
        (text(&lock, "pid").as_str(), text(&lock, "for").as_str()),
        ("77\n", "the runner: queue change\n")
    );
    assert!(said.is_empty() && slept.is_empty(), "{said:?} {slept:?}");
}

#[test]
fn a_live_holder_is_waited_for_and_said_once() {
    let lock = lock_at("live");
    held(&lock, "41", "the bug runner: release v1.154.3");
    let at = since(&lock);
    let lets_go = |n| {
        if n == 2 {
            fs::remove_dir_all(&lock).unwrap(); // its holder let go at the second look
        }
    };
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &["41"], &lets_go, &|_| String::new());
    assert_eq!(slept, [LOOK, LOOK]);
    assert_eq!(said, [format!("  waits for the bug runner's release v1.154.3 (since {at}), then pushes the queue change")]);
    assert_eq!(text(&lock, "pid"), "77\n");

    // a waiter that is no runner names itself, and a holder with no note is named by its pid
    fs::remove_dir_all(&lock).unwrap();
    held(&lock, "41", "");
    let at = since(&lock);
    let doctor = Step {
        who: "a doctor",
        what: "push and release of abc1234",
        next: "pushes abc1234 and releases",
    };
    let (said, _) = take(&lock, &doctor, &["41"], &lets_go, &|_| String::new());
    assert_eq!(said, [format!("  a doctor waits for the lock's holder (pid 41) (since {at}), then pushes abc1234 and releases")]);
    assert_eq!(
        text(&lock, "for"),
        "a doctor: push and release of abc1234\n"
    );
}

#[test]
fn a_new_holder_that_took_the_lock_meanwhile_is_said_too() {
    let lock = lock_at("new-holder");
    held(&lock, "41", "the bug runner: release v1.154.3");
    let changes = |n| match n {
        2 => {
            fs::write(lock.join("for"), "the bug runner: queue change\n").unwrap(); // 41 let go and 43 took it
            fs::write(lock.join("pid"), "43\n").unwrap();
        }
        4 => fs::remove_dir_all(&lock).unwrap(),
        _ => {}
    };
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &["41", "43"], &changes, &|_| {
        String::new()
    });
    let lines: Vec<&str> = said
        .iter()
        .map(|l| l.split(" (since").next().unwrap())
        .collect();
    assert_eq!(
        lines,
        [
            "  waits for the bug runner's release v1.154.3",
            "  waits for the bug runner's queue change"
        ]
    );
    assert_eq!((slept.len(), text(&lock, "pid").as_str()), (4, "77\n"));
}

#[test]
fn no_lock_is_taken_while_stopped_says_now() {
    let lock = lock_at("stopped");
    let there = Cell::new(true);
    let looks = |n| {
        if n < 3 {
            there.set(there.get() && !lock.exists()); // no lock while the stop is on
        }
    };
    let stopped = |n| {
        if n < 3 {
            "2026-11-11T10:00:00 now\n".to_string()
        } else {
            String::new()
        }
    }; // Start came at the third look
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &[], &looks, &stopped);
    assert_eq!(
        (slept.len(), there.get(), text(&lock, "pid").as_str()),
        (3, true, "77\n")
    );
    assert!(said.is_empty());

    // Stop after the current items holds no lock back
    let after = lock_at("stopped-after");
    let (_, slept) = take(&after, &QUEUE_CHANGE, &[], &|_| {}, &|_| {
        "2026-11-11T10:00:00 after\n".to_string()
    });
    assert!(slept.is_empty() && after.exists());

    // Stop now coming the moment the lock was made lets it go again, and it is taken at the next look
    let late = lock_at("stopped-late");
    let asked = Cell::new(0);
    let second = |_| {
        asked.set(asked.get() + 1);
        if asked.get() == 2 {
            "2026-11-11T10:00:00 now\n".to_string()
        } else {
            String::new()
        }
    };
    let gone = Cell::new(false);
    let (_, slept) = take(
        &late,
        &QUEUE_CHANGE,
        &[],
        &|_| gone.set(!late.exists()),
        &second,
    );
    assert_eq!(
        (slept, gone.get(), text(&late, "pid").as_str()),
        (vec![LOOK], true, "77\n")
    );
}

#[test]
fn each_runner_is_named_by_its_lane_and_a_doctor_by_who() {
    let of = |lane, builder, who| {
        let l = Lane::of(lane, builder, who, "");
        [l.who, l.tag, l.marks, l.folder]
    };
    assert_eq!(of("", "", ""), ["the runner", "", "", "app"]);
    assert_eq!(
        of("bugs", "", ""),
        ["the bug runner", "[bugs] ", "bugs", "bugs"]
    );
    assert_eq!(
        of("testfix", "", ""),
        ["the tests runner", "[testfix] ", "testfix", "tests"]
    );
    assert_eq!(
        of("tools", "", ""),
        ["the tools runner", "[tools] ", "", "tools"]
    ); // it shares the feature runner's shipped mark
    assert_eq!(
        of("refactor", "1", ""),
        ["the Refactor runner", "[refactor] ", "refactor", "refactor"]
    );
    assert_eq!(
        of("refactor", "2", ""),
        [
            "the Refactor runner",
            "[refactor 2] ",
            "refactor2",
            "refactor"
        ]
    );
    assert_eq!(
        of("bugs", "2", ""),
        ["the bug runner", "[bugs 2] ", "bugs2", "bugs"]
    ); // any build lane has more builders
    assert_eq!(of("nonsense", "", ""), ["the runner", "", "", "app"]);
    assert_eq!(
        of("bugs", "", "a doctor"),
        ["a doctor", "[bugs] ", "bugs", "bugs"]
    );
    assert_eq!(Lane::of("", "", "", "bugs").folder, "bugs"); // the board's Park names the row's queue folder
}

/// The two slots of a limit, in a temp folder of this test's own, not made yet
fn slots_at(name: &str) -> [PathBuf; 2] {
    let first = lock_at(name);
    let second = first.with_file_name(".ship.lock.2");
    [first, second]
}

/// The slots taken for pid 77 by `step`: the one it took and what was said. `alive`: the pids that run; `slept`: called at each sleep
fn take_slot(
    slots: &[PathBuf; 2],
    alive: &[&str],
    slept: &dyn Fn(usize),
) -> (PathBuf, Vec<String>, Vec<u64>) {
    let said = RefCell::new(vec![]);
    let sleeps = RefCell::new(vec![]);
    let w = LockWorld {
        stopped: &String::new,
        alive: &|pid| alive.contains(&pid),
        sleep: &|seconds| {
            sleeps.borrow_mut().push(seconds);
            slept(sleeps.borrow().len());
        },
        say: &|line| said.borrow_mut().push(line.to_string()),
    };
    let taken = w.hold_any(slots, "77", &QUEUE_CHANGE);
    (taken, said.into_inner(), sleeps.into_inner())
}

#[test]
fn a_free_slot_is_taken_while_the_other_is_held() {
    let slots = slots_at("one-free");
    held(&slots[0], "41", "the bug runner: cargo tests");
    let (taken, said, slept) = take_slot(&slots, &["41"], &|_| {});
    assert_eq!(
        (taken, text(&slots[1], "pid").as_str()),
        (slots[1].clone(), "77\n")
    );
    assert!(said.is_empty() && slept.is_empty(), "{said:?} {slept:?}");
}

#[test]
fn a_third_waits_while_two_hold_the_slots_and_goes_when_one_ends() {
    let slots = slots_at("third");
    held(&slots[0], "41", "the bug runner: cargo tests");
    held(&slots[1], "42", "the tests runner: release suite");
    let at = since(&slots[0]);
    let ends = |n| {
        if n == 2 {
            fs::remove_dir_all(&slots[1]).unwrap();
        }
    };
    let (taken, said, slept) = take_slot(&slots, &["41", "42"], &ends);
    assert_eq!(slept, [LOOK, LOOK]);
    assert_eq!(
        said,
        [format!(
            "  waits for the bug runner's cargo tests (since {at}), then pushes the queue change"
        )]
    );
    assert_eq!(
        (
            taken,
            text(&slots[0], "pid").as_str(),
            text(&slots[1], "pid").as_str()
        ),
        (slots[1].clone(), "41\n", "77\n")
    );
}

#[test]
fn a_slot_whose_holder_is_gone_is_taken() {
    let slots = slots_at("one-dead");
    held(&slots[0], "41", "the bug runner: cargo tests");
    held(&slots[1], "42", "the tests runner: release suite");
    let (taken, said, slept) = take_slot(&slots, &["41"], &|_| {});
    assert_eq!(
        (taken, text(&slots[0], "pid").as_str()),
        (slots[1].clone(), "41\n")
    );
    assert!(said.is_empty() && slept.is_empty(), "{said:?} {slept:?}");
}
