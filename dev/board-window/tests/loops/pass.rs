use jiff::Zoned;
use prw_dev::control::SessionHost;
use prw_dev::loops::nap::Nap;
use prw_dev::loops::pass::Pass;
use prw_dev::loops::passworld::PassWorld;

struct FakePass {
    code: String,
    came: bool,
    restarted: bool,
    said: Vec<String>,
}

impl PassWorld for FakePass {
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn sleep(&mut self, _: u64) {}
    fn came(&mut self) -> bool {
        self.came
    }
    fn restart_held(&mut self) -> bool {
        false
    }
    fn unstop(&mut self) {}
    fn gate(&mut self) -> bool {
        true
    }
    fn week_full(&mut self) -> bool {
        false
    }
    fn room(&mut self) -> String {
        String::new()
    }
    fn now(&mut self) -> Zoned {
        Zoned::now()
    }
    fn gate_file(&mut self) -> String {
        String::new()
    }
    fn lock(&mut self) -> String {
        String::new()
    }
    fn idle(&mut self) -> bool {
        false
    }
    fn set_idle(&mut self, _: bool) {}
    fn pause_mark(&mut self) -> String {
        String::new()
    }
    fn wait_now(&mut self) -> String {
        String::new()
    }
    fn waiting(&mut self, _: &str) {}
    fn code(&mut self) -> String {
        self.code.clone()
    }
    fn restart_me(&mut self) {
        self.restarted = true;
    }
}

#[test]
fn the_room_time_is_the_last_gate_note_of_the_refusal() {
    let words = "2026-11-11 11:10 [tools] started\nBuild waits for room: Room about Thu 14:20\nBuild waits for room: the week is 91% used. Room about 11:31\n";
    assert_eq!(Pass::room_of(words), "11:31");
    assert_eq!(Pass::room_of(""), "");
    assert_eq!(Pass::room_of("Room about 09:00"), "");
}

#[test]
fn a_new_stamp_counts_unless_a_lane_other_than_tools_sees_only_files_it_ignores() {
    let board = vec!["dev/board-window/src/board.rs".to_string()];
    let nap = vec!["dev/board-window/src/loops/nap.rs".to_string()];
    assert!(!Pass::stamp_counts("bugs", Some(&board)));
    assert!(Pass::stamp_counts("bugs", Some(&nap)));
    assert!(Pass::stamp_counts("tools", Some(&board)));
    assert!(Pass::stamp_counts("bugs", None));
}

#[test]
fn new_code_restarts_on_other_code_unless_the_stop_file_came() {
    let mut changed = FakePass {
        code: "new".into(),
        came: false,
        restarted: false,
        said: vec![],
    };
    assert!(Nap::new_code(&mut changed, "old"));
    assert!(changed.restarted);

    let mut same = FakePass {
        code: "new".into(),
        came: false,
        restarted: false,
        said: vec![],
    };
    assert!(!Nap::new_code(&mut same, "new"));
    assert!(!same.restarted);

    let mut stopped = FakePass {
        code: "new".into(),
        came: true,
        restarted: false,
        said: vec![],
    };
    assert!(!Nap::new_code(&mut stopped, "old"));
    assert!(!stopped.restarted);
}

fn up(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

#[test]
fn a_worker_leaves_the_stop_while_another_worker_of_its_lane_is_up() {
    assert!(!Pass::last_of_lane(
        "pr-watch-bugs-2",
        &up(&["pr-watch-bugs", "pr-watch-bugs-2"])
    ));
    assert!(!Pass::last_of_lane(
        "pr-watch-bugs",
        &up(&["pr-watch-bugs", "pr-watch-bugs-3"])
    ));
}

#[test]
fn the_last_worker_of_a_lane_deletes_the_stop() {
    assert!(Pass::last_of_lane(
        "pr-watch-bugs-2",
        &up(&["pr-watch-bugs-2"])
    ));
    assert!(Pass::last_of_lane("pr-watch-bugs", &up(&["pr-watch-bugs"])));
}

#[test]
fn another_lanes_workers_never_hold_the_stop() {
    assert!(Pass::last_of_lane(
        "pr-watch-bugs",
        &up(&["pr-watch-testfix", "pr-watch-testfix-2", "pr-watch-bugs"])
    ));
}

#[test]
fn a_session_named_only_like_the_lane_is_no_worker() {
    assert!(Pass::last_of_lane(
        "pr-watch-bugs",
        &up(&["pr-watch-bugs", "pr-watch-bugs-x", "pr-watch-bugs-1"])
    ));
}

struct Host {
    up: Vec<String>,
    read: bool,
}

impl SessionHost for Host {
    fn has(&self, name: &str) -> bool {
        self.up.iter().any(|up| up == name)
    }
    fn check(&self, name: &str) -> Result<bool, prw_dev::Error> {
        if self.read {
            Ok(self.has(name))
        } else {
            Err(prw_dev::Error::Failed("ps: exit 1".into()))
        }
    }
    fn start(&self, _: &str, _: &str) {}
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        if self.read {
            self.up.clone()
        } else {
            Vec::new()
        }
    }
    fn listed(&self) -> Result<Vec<String>, prw_dev::Error> {
        if self.read {
            Ok(self.up.clone())
        } else {
            Err(prw_dev::Error::Failed("ps: exit 1".into()))
        }
    }
}

struct ListFails;

impl SessionHost for ListFails {
    fn has(&self, _: &str) -> bool {
        true
    }
    fn start(&self, _: &str, _: &str) {}
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        Vec::new()
    }
    fn listed(&self) -> Result<Vec<String>, prw_dev::Error> {
        Err(prw_dev::Error::Failed("ps: exit 1".into()))
    }
}

#[test]
fn the_session_host_decides_who_deletes_the_stop() {
    let both = Host {
        up: up(&["pr-watch-bugs", "pr-watch-bugs-2"]),
        read: true,
    };
    assert!(!Pass::may_unstop("pr-watch-bugs-2", &both));
    let alone = Host {
        up: up(&["pr-watch-bugs-2"]),
        read: true,
    };
    assert!(Pass::may_unstop("pr-watch-bugs-2", &alone));
    let none = Host {
        up: vec![],
        read: true,
    };
    assert!(Pass::may_unstop("pr-watch-bugs", &none));
}

#[test]
fn a_session_host_that_cannot_be_read_keeps_the_stop() {
    let unread = Host {
        up: up(&["pr-watch-bugs"]),
        read: false,
    };
    assert!(!Pass::may_unstop("pr-watch-bugs", &unread));
}

#[test]
fn a_session_list_that_fails_alone_keeps_the_stop() {
    assert!(ListFails.check("pr-watch-bugs").is_ok());
    assert!(!Pass::may_unstop("pr-watch-bugs", &ListFails));
}
