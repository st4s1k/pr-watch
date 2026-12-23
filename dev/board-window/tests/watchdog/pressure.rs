use prw_dev::control::holds::{Holds, Pause, Stop, ALL};
use prw_dev::error::Error;
use prw_dev::reader::procs::Proc;
use prw_dev::watchdog::autoscale::{LaneInfo, PRIORITY_LANES};
use prw_dev::watchdog::pressure::{
    held, level, tick, top_of, wait_for_room, Level, PressureWorld, CROWDED_WHY, KEPT, PROC_WHY,
};
use prw_dev::watchdog::state::WatchState;
use std::cell::RefCell;
use std::collections::BTreeMap;

struct CellFake(RefCell<Fake>);

impl std::ops::Deref for CellFake {
    type Target = RefCell<Fake>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Default)]
struct Fake {
    count: u32,
    files: BTreeMap<String, String>,
    holds: Holds,
    said: Vec<String>,
    workers: BTreeMap<&'static str, u32>,
    sweeps: usize,
    cut_short: bool,
    refuse: bool,
}

fn fake(count: u32) -> CellFake {
    CellFake(RefCell::new(Fake {
        count,
        workers: [("bugs", 3), ("app", 1)].into(),
        ..Fake::default()
    }))
}

fn look(w: &CellFake, count: u32) {
    w.borrow_mut().count = count;
    tick(w, w);
}

fn pause_why(w: &CellFake) -> Option<String> {
    w.borrow().holds.paused.get(ALL).map(|p| p.why.clone())
}

impl WatchState for CellFake {
    fn tools(&self) -> String {
        "/t".into()
    }
    fn read(&self, name: &str) -> String {
        self.borrow().files.get(name).cloned().unwrap_or_default()
    }
    fn write(&self, name: &str, text: &str) {
        self.borrow_mut().files.insert(name.into(), text.into());
    }
    fn there(&self, name: &str) -> bool {
        self.borrow().files.contains_key(name)
    }
    fn lane_mark(&self, _key: &str, _kind: &str) -> String {
        String::new()
    }
    fn set_lane_mark(&self, _key: &str, _kind: &str, _text: &str) {}
    fn say(&self, line: &str) {
        self.borrow_mut().said.push(line.into());
    }
    fn lines(&self) -> Vec<String> {
        vec![]
    }
    fn stopped(&self) -> bool {
        false
    }
    fn holds(&self) -> Result<Holds, Error> {
        Ok(self.borrow().holds.clone())
    }
    fn keep_stop(&self, _id: &str, _stop: &Stop) {}
    fn set_pause(&self, key: &str, why: Option<&str>) {
        let paused = &mut self.borrow_mut().holds.paused;
        match why {
            Some(why) => {
                let pause = Pause {
                    at: "now".into(),
                    why: why.into(),
                    by_scan: false,
                };
                paused.insert(key.into(), pause);
            }
            None => {
                paused.remove(key);
            }
        }
    }
}

impl PressureWorld for CellFake {
    fn count(&self) -> Option<(u32, u32)> {
        Some((self.borrow().count, 5333))
    }
    fn top(&self) -> String {
        assert!(!std::mem::take(&mut self.borrow_mut().cut_short), "cut");
        "cargo 900 (ppid 7 x900)".into()
    }
    fn workers(&self) -> Vec<(LaneInfo, u32)> {
        let w = self.borrow();
        PRIORITY_LANES
            .iter()
            .filter_map(|&lane| Some((lane, *w.workers.get(lane.id)?)))
            .collect()
    }
    fn set_workers(&self, lane: LaneInfo, workers: u32) -> Result<(), Error> {
        let mut w = self.borrow_mut();
        if w.refuse {
            return Err(Error::Refused("sessions.json is locked".into()));
        }
        w.workers.insert(lane.id, workers);
        Ok(())
    }
    fn sweep(&self) {
        self.borrow_mut().sweeps += 1;
    }
}

#[test]
fn at_60_percent_workers_cap_to_1_and_top_processes_said_once() {
    let w = fake(0);
    look(&w, 3300);
    look(&w, 3400);
    assert!(held(&w));
    assert_eq!(w.borrow().workers["bugs"], 1);
    assert_eq!(
        w.borrow().said,
        ["watchdog: process count 61 % (3300 of 5333): workers capped to 1, no new sessions; top: cargo 900 (ppid 7 x900)"]
    );
    assert_eq!(pause_why(&w), None);
}

#[test]
fn at_80_percent_runners_pause_and_test_leftovers_sweep_once() {
    let w = fake(0);
    look(&w, 4300);
    look(&w, 4400);
    assert_eq!(pause_why(&w).as_deref(), Some(PROC_WHY));
    assert_eq!(w.borrow().sweeps, 1);
    let paused = w
        .borrow()
        .said
        .iter()
        .filter(|line| line.contains("runners paused"))
        .count();
    assert_eq!(paused, 1);
}

#[test]
fn a_maintainers_pause_stays_through_and_after_recovery() {
    let w = fake(0);
    w.set_pause(ALL, Some("mine"));
    look(&w, 4300);
    assert_eq!(pause_why(&w).as_deref(), Some("mine"));
    look(&w, 2100);
    assert_eq!(pause_why(&w).as_deref(), Some("mine"));
    assert_eq!(
        w.borrow().said.last().unwrap(),
        "watchdog: process count back to 39 %: workers restored"
    );
}

#[test]
fn below_50_percent_resumes_and_restores_workers() {
    let w = fake(0);
    look(&w, 4300);
    look(&w, 2900);
    assert!(held(&w));
    assert_eq!(pause_why(&w).as_deref(), Some(PROC_WHY));
    look(&w, 2600);
    assert!(!held(&w));
    assert_eq!(pause_why(&w), None);
    assert_eq!(w.borrow().workers["bugs"], 3);
    assert_eq!(
        w.borrow().said.last().unwrap(),
        "watchdog: process count back to 48 %: runners resumed"
    );
}

fn calm_with_a_refused_write() -> CellFake {
    let w = fake(0);
    look(&w, 4300);
    look(&w, 2900);
    w.borrow_mut().refuse = true;
    look(&w, 2600);
    w
}

#[test]
fn a_count_that_cannot_be_written_back_is_kept() {
    let w = calm_with_a_refused_write();
    assert_eq!(w.read(KEPT), "bugs=3\n");
    assert_eq!(w.borrow().workers["bugs"], 1);
    let said = w.borrow().said.clone();
    assert_eq!(
        said[said.len() - 2..],
        [
            "watchdog: could not restore the workers of bugs: sessions.json is locked: tried again at the next look",
            "watchdog: process count back to 48 %: runners resumed",
        ]
    );
    look(&w, 2600);
    assert_eq!(w.read(KEPT), "bugs=3\n");
    assert_eq!(w.borrow().said, said);
}

#[test]
fn the_kept_count_is_written_at_the_next_calm_look() {
    let w = calm_with_a_refused_write();
    w.borrow_mut().refuse = false;
    look(&w, 2600);
    assert_eq!(w.borrow().workers["bugs"], 3);
    assert_eq!(w.read(KEPT), "");
    let said = w.borrow().said.clone();
    assert_eq!(said.last().unwrap(), "watchdog: workers of bugs restored");
    look(&w, 2600);
    assert_eq!(w.borrow().said, said);
}

#[test]
fn a_cap_that_cannot_be_written_says_so() {
    let w = fake(0);
    w.borrow_mut().refuse = true;
    look(&w, 4300);
    assert_eq!(
        w.borrow().said[0],
        "watchdog: could not cap the workers of bugs: sessions.json is locked"
    );
    assert_eq!(w.read(KEPT), "bugs=3\n");
}

#[test]
fn crowded_again_keeps_the_count_that_still_waits() {
    let w = calm_with_a_refused_write();
    look(&w, 4300);
    assert_eq!(w.read(KEPT), "bugs=3\n");
    w.borrow_mut().refuse = false;
    look(&w, 2600);
    assert_eq!(w.borrow().workers["bugs"], 3);
}

#[test]
fn a_count_set_while_the_kept_one_waits_stays() {
    let w = calm_with_a_refused_write();
    w.borrow_mut().refuse = false;
    w.borrow_mut().workers.insert("bugs", 2);
    let said = w.borrow().said.clone();
    look(&w, 2600);
    assert_eq!(w.borrow().workers["bugs"], 2);
    assert_eq!(w.read(KEPT), "");
    assert_eq!(w.borrow().said, said);
}

#[test]
fn a_count_set_while_crowded_stays() {
    let w = fake(0);
    look(&w, 4300);
    w.borrow_mut().workers.insert("bugs", 2);
    look(&w, 2600);
    assert_eq!(w.borrow().workers["bugs"], 2);
}

#[test]
fn crowded_again_keeps_the_count_set_meanwhile() {
    let w = calm_with_a_refused_write();
    w.borrow_mut().refuse = false;
    w.borrow_mut().workers.insert("bugs", 2);
    look(&w, 4300);
    assert_eq!(w.borrow().workers["bugs"], 1);
    look(&w, 2600);
    assert_eq!(w.borrow().workers["bugs"], 2);
}

#[test]
fn a_lane_never_capped_keeps_its_count() {
    let w = fake(0);
    w.borrow_mut().refuse = true;
    look(&w, 4300);
    w.borrow_mut().refuse = false;
    look(&w, 2600);
    assert_eq!(w.borrow().workers["bugs"], 3);
    assert_eq!(w.read(KEPT), "");
}

#[test]
fn below_50_percent_takes_back_the_pauses_a_lanes_resume_copied_and_keeps_the_maintainers() {
    let w = fake(0);
    look(&w, 4300);
    let pause = |why: &str| Pause {
        at: "then".into(),
        why: why.into(),
        by_scan: false,
    };
    w.borrow_mut().holds.paused = [
        ("bugs".to_string(), pause(PROC_WHY)),
        ("tools".to_string(), pause(PROC_WHY)),
        ("app".to_string(), pause("mine")),
    ]
    .into();
    look(&w, 0);
    let paused = w.borrow().holds.paused.clone();
    assert_eq!(paused, [("app".to_string(), pause("mine"))].into());
    assert!(
        w.borrow().said.last().unwrap().ends_with("runners resumed"),
        "{:?}",
        w.borrow().said
    );
}

#[test]
fn level_boundaries() {
    use Level::{Calm, High, Severe};
    assert_eq!(level(9000, 0, High), High);
    for (count, was, now) in [
        (49, Severe, Calm),
        (50, Calm, Calm),
        (50, High, High),
        (59, Calm, Calm),
        (60, Calm, High),
        (60, Severe, Severe),
        (79, Calm, High),
        (80, Calm, Severe),
    ] {
        assert_eq!(level(count, 100, was), now, "{count} after {was:?}");
    }
}

#[test]
fn top_processes_are_counted_by_name_with_their_main_parent() {
    let proc = |ppid: &str, command: &str| Proc {
        pid: "1".into(),
        ppid: ppid.into(),
        secs: 0,
        command: command.into(),
    };
    let table = [
        proc("7", "/bin/sleep 5"),
        proc("7", "sleep 9"),
        proc("8", "sleep 1"),
        proc("1", "tmux new"),
    ];
    assert_eq!(top_of(&table), "sleep 3 (ppid 7 x2), tmux 1 (ppid 1 x1)");
}

#[test]
fn a_look_cut_short_keeps_the_real_worker_counts() {
    let w = fake(0);
    w.borrow_mut().cut_short = true;
    let cut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| look(&w, 3300)));
    assert!(cut.is_err());
    look(&w, 3300);
    look(&w, 2100);
    assert_eq!(w.borrow().workers["bugs"], 3);
}

#[test]
fn a_start_waits_for_room_and_says_so_once_and_a_stop_ends_the_wait() {
    let looks = std::cell::Cell::new(0);
    let said = RefCell::new(vec![]);
    let say = |line: &str| said.borrow_mut().push(line.to_string());
    let held = || {
        looks.set(looks.get() + 1);
        looks.get() < 4
    };
    wait_for_room(&held, &|| false, &say, &|_| {});
    assert_eq!(looks.get(), 4);
    assert_eq!(*said.borrow(), [CROWDED_WHY]);
    wait_for_room(&|| true, &|| true, &say, &|_| {
        panic!("a stop waits for nothing")
    });
}
