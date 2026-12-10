use super::super::nap::Nap;
use super::super::passworld::PassWorld;
use super::Pass;
use jiff::Zoned;

struct FakePass {
    lane: &'static str,
    code: String,
    diff: Option<Vec<String>>,
    restarted: bool,
    said: Vec<String>,
}

impl PassWorld for FakePass {
    fn say(&mut self, line: &str) {
        self.said.push(line.to_string());
    }
    fn sleep(&mut self, _: u64) {}
    fn came(&mut self) -> bool {
        false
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
    fn lane_name(&mut self) -> String {
        self.lane.to_string()
    }
    fn code_diff(&mut self) -> Option<Vec<String>> {
        self.diff.clone()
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
fn new_code_ignores_ui_only_diffs_for_non_tools_lanes() {
    let mut ui_only = FakePass {
        lane: "bugs",
        code: "new".into(),
        diff: Some(vec!["dev/board-window/src/board.rs".into()]),
        restarted: false,
        said: vec![],
    };
    assert!(!Nap::new_code(&mut ui_only, "old"));
    assert!(!ui_only.restarted);

    let mut loop_change = FakePass {
        lane: "bugs",
        code: "new".into(),
        diff: Some(vec!["dev/board-window/src/loops/nap.rs".into()]),
        restarted: false,
        said: vec![],
    };
    assert!(Nap::new_code(&mut loop_change, "old"));
    assert!(loop_change.restarted);

    let mut tools_ui = FakePass {
        lane: "tools",
        code: "new".into(),
        diff: Some(vec!["dev/board-window/src/board.rs".into()]),
        restarted: false,
        said: vec![],
    };
    assert!(Nap::new_code(&mut tools_ui, "old"));
    assert!(tools_ui.restarted);
}
