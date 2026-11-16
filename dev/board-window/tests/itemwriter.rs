// `prw-dev item` (cmds/itemwriter.rs): the call refused with no yes, M with no size, the settings asked for the lane and size, the session
// started in its own tmux session, and no file under queue/ written by it. A fake tmux and a temp folder: nothing real runs.
use prw_dev::cmds::told::Told;
use prw_dev::cmds::itemwriter::{id_of, item_on, parse, settings_call, PREFIX};
use prw_dev::control::Tmux;
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

fn args(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| w.to_string()).collect()
}

fn folder(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("itemwriter-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("queue")).unwrap();
    d
}

/// A tmux that "runs" the session at once: it writes the answer the session would
struct Fake {
    started: RefCell<Vec<(String, String)>>,
    tools: PathBuf,
}

impl Tmux for Fake {
    fn has(&self, _: &str) -> bool {
        false
    }
    fn start(&self, name: &str, command: &str) {
        self.started.borrow_mut().push((name.to_string(), command.to_string()));
        let id = name.trim_start_matches(PREFIX);
        fs::write(self.tools.join("sessions").join(format!("item-{id}.answer")), "READY fix-it app 3rd\n").unwrap();
    }
    fn kill(&self, _: &str) {}
    fn list(&self) -> Vec<String> {
        vec![]
    }
}

#[test]
fn a_call_with_no_confirmed_words_is_refused() {
    assert!(parse(&args(&["app", "fix", "the", "button"])).unwrap_err().to_string().contains("Confirmed"));
    assert!(parse(&args(&["app", "--confirmed", "  ", "fix"])).is_err());
}

#[test]
fn no_size_is_m_and_a_size_is_kept() {
    let r = parse(&args(&["tools", "--confirmed", "yes", "fix", "it"])).unwrap();
    assert_eq!((r.size.as_str(), r.words.as_str()), ("M", "fix it"));
    assert_eq!(parse(&args(&["tools", "--confirmed", "yes", "--size", "S", "fix"])).unwrap().size, "S");
    assert!(parse(&args(&["tools", "--confirmed", "yes", "--size", "XXL", "fix"])).is_err());
}

#[test]
fn the_settings_are_asked_for_the_lane_and_size_at_the_plan_stage() {
    assert_eq!(settings_call("tools", "L"), args(&["tools", "--stage", "plan", "--size", "L", "--says-default"]));
    assert_eq!(settings_call("app", "M"), args(&["--stage", "plan", "--size", "M", "--says-default"]));
    assert_eq!(settings_call("tests", "S")[0], "testfix");
}

#[test]
fn the_session_starts_in_its_own_tmux_session_and_its_answer_is_printed_and_queue_is_untouched() {
    let tools = folder("run");
    let fake = Fake { started: RefCell::new(vec![]), tools: tools.clone() };
    let Told { code, out, .. } = item_on(&tools, &fake, &args(&["app", "--confirmed", "yes", "Fix", "it"]), Duration::from_millis(1));
    assert_eq!((code, out.as_str()), (0, "READY fix-it app 3rd\n"));
    let started = fake.started.borrow();
    assert_eq!(started[0].0, format!("{PREFIX}{}", id_of("Fix it")));
    assert!(started[0].1.ends_with("item run fix-it"));
    assert_eq!(fs::read_dir(tools.join("queue")).unwrap().count(), 0, "nothing written under queue/");
}
