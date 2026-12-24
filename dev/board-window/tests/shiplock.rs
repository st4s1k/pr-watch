use prw_dev::ship::hold::{line_of, ticket, LockWorld, Step, LOOK};
use prw_dev::ship::lane::Lane;
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};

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

fn lock_at(name: &str) -> PathBuf {
    let state = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("shiplock-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    state.join(".ship.lock")
}

fn held(lock: &Path, pid: &str, note: &str) {
    fs::create_dir(lock).unwrap();
    fs::write(lock.join("for"), format!("{note}\n")).unwrap();
    fs::write(lock.join("pid"), format!("{pid}\n")).unwrap();
}

fn text(lock: &Path, name: &str) -> String {
    fs::read_to_string(lock.join(name)).unwrap_or_default()
}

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
        ahead: false,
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
            fs::remove_dir_all(&lock).unwrap();
        }
    };
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &["41"], &lets_go, &|_| String::new());
    assert_eq!(slept, [LOOK, LOOK]);
    assert_eq!(
        said,
        [
            format!("  waits for the bug runner's release v1.154.3 (since {at}), then pushes the queue change"),
            "  waited its turn and now pushes the queue change".to_string()
        ]
    );
    assert_eq!(text(&lock, "pid"), "77\n");

    fs::remove_dir_all(&lock).unwrap();
    held(&lock, "41", "");
    let at = since(&lock);
    let doctor = Step {
        who: "a doctor",
        what: "push and release of abc1234",
        next: "pushes abc1234 and releases",
    };
    let (said, _) = take(&lock, &doctor, &["41"], &lets_go, &|_| String::new());
    assert_eq!(
        said,
        [
            format!("  a doctor waits for the lock's holder (pid 41) (since {at}), then pushes abc1234 and releases"),
            "  a doctor waited its turn and now pushes abc1234 and releases".to_string()
        ]
    );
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
            fs::write(lock.join("for"), "the bug runner: queue change\n").unwrap();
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
            "  waits for the bug runner's queue change",
            "  waited its turn and now pushes the queue change"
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
            let waiting = fs::read_dir(line_of(&lock)).map_or(0, Iterator::count);
            there.set(there.get() && !lock.exists() && waiting == 0);
        }
    };
    let stopped = |n| {
        if n < 3 {
            "2026-11-11T10:00:00 now\n".to_string()
        } else {
            String::new()
        }
    };
    let (said, slept) = take(&lock, &QUEUE_CHANGE, &[], &looks, &stopped);
    assert_eq!(
        (slept.len(), there.get(), text(&lock, "pid").as_str()),
        (3, true, "77\n")
    );
    assert_eq!(said, Vec::<String>::new());

    let after = lock_at("stopped-after");
    let (_, slept) = take(&after, &QUEUE_CHANGE, &[], &|_| {}, &|_| {
        "2026-11-11T10:00:00 after\n".to_string()
    });
    assert!(slept.is_empty() && after.exists());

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
    let of = |lane, worker, who| {
        let l = Lane::of(lane, worker, who, "");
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
        ["the tools runner", "[tools] ", "tools", "tools"]
    );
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
    );
    assert_eq!(of("nonsense", "", ""), ["the runner", "", "", "app"]);
    assert_eq!(
        of("bugs", "", "a doctor"),
        ["a doctor", "[bugs] ", "bugs", "bugs"]
    );
    assert_eq!(Lane::of("", "", "", "bugs").folder, "bugs");
}

fn slots_at(name: &str) -> [PathBuf; 2] {
    let first = lock_at(name);
    let second = first.with_file_name(".ship.lock.2");
    [first, second]
}

fn take_slot(
    slots: &[PathBuf; 2],
    alive: &[&str],
    ahead: bool,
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
        ahead,
    };
    let taken = w.hold_any(slots, "77", &QUEUE_CHANGE);
    (taken, said.into_inner(), sleeps.into_inner())
}

#[test]
fn a_free_slot_is_taken_while_the_other_is_held() {
    let slots = slots_at("one-free");
    held(&slots[0], "41", "the bug runner: cargo tests");
    let (taken, said, slept) = take_slot(&slots, &["41"], false, &|_| {});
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
    let (taken, said, slept) = take_slot(&slots, &["41", "42"], false, &ends);
    assert_eq!(slept, [LOOK, LOOK]);
    assert_eq!(
        said,
        [
            format!(
                "  waits for the bug runner's cargo tests (since {at}), then pushes the queue change"
            ),
            "  waited its turn and now pushes the queue change".to_string()
        ]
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
    let (taken, said, slept) = take_slot(&slots, &["41"], false, &|_| {});
    assert_eq!(
        (taken, text(&slots[0], "pid").as_str()),
        (slots[1].clone(), "41\n")
    );
    assert!(said.is_empty() && slept.is_empty(), "{said:?} {slept:?}");
}

fn waits_in_line(lock: &Path, pid: &str) -> PathBuf {
    let line = line_of(lock);
    fs::create_dir_all(&line).unwrap();
    let place = line.join(ticket(1, 1, pid));
    fs::write(&place, "").unwrap();
    place
}

#[test]
fn an_earlier_hand_push_gets_the_lock_before_a_later_runner() {
    let lock = lock_at("in-turn");
    held(&lock, "41", "the bug runner: release v1.154.3");
    let hand = waits_in_line(&lock, "50");
    let turns = |n| match n {
        2 | 6 => fs::remove_dir_all(&lock).unwrap(),
        4 => {
            assert!(!lock.exists(), "77 took the lock out of turn");
            held(&lock, "50", "a push by hand: push to main");
            fs::remove_file(&hand).unwrap();
        }
        _ => assert!(n < 9, "77 never got the lock"),
    };
    take(&lock, &QUEUE_CHANGE, &["41", "50"], &turns, &|_| {
        String::new()
    });
    assert_eq!(text(&lock, "pid"), "77\n");
    assert_eq!(fs::read_dir(line_of(&lock)).unwrap().count(), 0);
}

#[test]
fn a_dead_waiter_does_not_hold_up_the_line() {
    let lock = lock_at("dead-waiter");
    let gone = waits_in_line(&lock, "60");
    let (_, slept) = take(&lock, &QUEUE_CHANGE, &[], &|_| {}, &|_| String::new());
    assert!(slept.is_empty(), "{slept:?}");
    assert_eq!(text(&lock, "pid"), "77\n");
    assert!(!gone.exists());
}

#[test]
fn the_ship_lock_holder_takes_the_next_free_slot_first() {
    let slots = slots_at("ahead");
    held(&slots[0], "41", "the bug runner: cargo tests");
    held(&slots[1], "42", "the tests runner: release suite");
    let earlier = waits_in_line(&slots[0], "43");
    let ends = |n| {
        if n == 2 {
            fs::remove_dir_all(&slots[1]).unwrap();
        }
        assert!(n < 5, "the holder of the ship lock still waits");
    };
    let (taken, _, _) = take_slot(&slots, &["41", "42", "43"], true, &ends);
    assert_eq!(taken, slots[1]);
    assert!(earlier.exists());
}

#[test]
fn a_ship_that_joins_after_a_hand_check_waits_behind_it() {
    let slots = slots_at("hand-first");
    held(&slots[0], "41", "the bug runner: cargo tests");
    held(&slots[1], "42", "the tests runner: release suite");
    let line = line_of(&slots[0]);
    fs::create_dir_all(&line).unwrap();
    let hand = line.join(ticket(0, 1, "50"));
    fs::write(&hand, "").unwrap();
    let ends = |n| {
        if n == 2 {
            fs::remove_dir_all(&slots[1]).unwrap();
        }
        if n == 4 {
            assert!(!slots[1].exists(), "a later ship took the slot first");
            fs::remove_file(&hand).unwrap();
        }
        assert!(n < 8, "the ship never got a slot");
    };
    let (taken, _, _) = take_slot(&slots, &["41", "42", "50"], true, &ends);
    assert_eq!(taken, slots[1]);
}

#[test]
fn try_hold_any_takes_slot_only_when_every_slot_is_free_and_no_live_waiter_is_in_line() {
    let try_take = |slots: &[PathBuf; 2], alive: &[&str]| {
        let w = LockWorld {
            stopped: &String::new,
            alive: &|pid| alive.contains(&pid),
            sleep: &|_| panic!("try_hold_any must never sleep"),
            say: &|_| panic!("try_hold_any must never log"),
            ahead: false,
        };
        w.try_hold_any(slots, "77", &QUEUE_CHANGE)
    };

    let free = slots_at("try-free");
    assert_eq!(try_take(&free, &[]), Some(free[0].clone()));
    assert_eq!(text(&free[0], "pid"), "77\n");

    let first_busy = slots_at("try-first-busy");
    held(&first_busy[0], "41", "the bug runner: cargo tests");
    assert_eq!(try_take(&first_busy, &["41"]), None);
    assert!(!first_busy[1].exists());

    let second_busy = slots_at("try-second-busy");
    held(&second_busy[1], "42", "the tests runner: release suite");
    assert_eq!(try_take(&second_busy, &["42"]), None);
    assert!(!second_busy[0].exists());

    let live_waiter = slots_at("try-live-waiter");
    let waiter = waits_in_line(&live_waiter[0], "50");
    assert_eq!(try_take(&live_waiter, &["50"]), None);
    assert!(!live_waiter[0].exists() && waiter.exists());

    let dead_waiter = slots_at("try-dead-waiter");
    let gone_waiter = waits_in_line(&dead_waiter[0], "60");
    assert_eq!(try_take(&dead_waiter, &[]), Some(dead_waiter[0].clone()));
    assert!(!gone_waiter.exists());

    let dead_slot = slots_at("try-dead-slot");
    held(&dead_slot[0], "41", "the bug runner: cargo tests");
    held(&dead_slot[1], "42", "the tests runner: release suite");
    assert_eq!(try_take(&dead_slot, &[]), Some(dead_slot[0].clone()));
    assert_eq!(text(&dead_slot[0], "pid"), "77\n");
    assert!(!dead_slot[1].exists());
}
