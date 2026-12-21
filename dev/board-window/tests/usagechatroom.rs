use crate::usagecase;

use prw_dev::cmds::usage::chatroom::ChatRoom;
use serde_json::Value;
use std::io::Write;
use usagecase::{now, Case};

const RESET: &str = "2026-07-20T07:00:00+02:00";

fn reset() -> i64 {
    RESET.parse::<jiff::Timestamp>().unwrap().as_millisecond()
}

#[test]
fn the_room_is_the_line_s_climb_to_the_next_seven() {
    let c = Case::new("chatroom-room");
    c.reading(47.0, reset(), Value::Null);
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), now());
    let (per_day, room) = (53.0 / 113.0 * 24.0, 53.0 * 17.0 / 113.0);
    assert_eq!(
        said.as_deref(),
        Some(format!("now 14:00 · week: used 47.0 %, line 47.0 % now +{per_day:.1} %/day to Monday 07:00, room {room:.1} % until tomorrow 07:00 (all work). start agents only within room.").as_str())
    );
}

#[test]
fn the_week_line_starts_with_the_local_time_now() {
    let c = Case::new("chatroom-time-now");
    let at_2033 = "2026-07-15T20:33:00+02:00"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .as_millisecond();
    c.write(
        "usage",
        "usage-live.json",
        &serde_json::json!({
            "at": usagecase::iso(at_2033),
            "window": 10.0,
            "window_reset": usagecase::iso(at_2033 + usagecase::HOUR),
            "week": 47.0,
            "week_reset": usagecase::iso(reset()),
        }),
    );
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), at_2033).unwrap();
    assert!(said.starts_with("now 20:33 · week: used 47.0 %"), "{said}");
}

#[test]
fn a_full_week_has_no_room() {
    let c = Case::new("chatroom-full");
    c.reading(100.0, reset(), Value::Null);
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), now()).unwrap();
    assert!(
        said.contains("room 0.0 % until tomorrow 07:00")
            && said.ends_with(" no room: start only agents the maintainer asked for."),
        "{said}"
    );
}

#[test]
fn no_calibration_says_nothing() {
    let c = Case::new("chatroom-none");
    assert_eq!(ChatRoom::words(&c.world(|| Ok(Value::Null)), now()), None);
}

mod hook {
    use serde_json::{json, Value};
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    pub struct Home(pub PathBuf);

    impl Home {
        pub fn new(name: &str) -> Home {
            let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join(format!("chatroom-hook-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("dev/state")).unwrap();
            std::fs::create_dir_all(dir.join(".pr-watch")).unwrap();
            Home(dir)
        }

        pub fn mode(&self, mode: &str) {
            std::fs::write(
                self.0.join(".pr-watch/dev-mode.json"),
                json!({ "mode": mode }).to_string(),
            )
            .unwrap();
        }

        pub fn prompt(&self, title: &str) -> String {
            let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
                .args(["run", "chat-room"])
                .env("HOME", &self.0)
                .env("PR_WATCH_TOOLS", self.0.join("dev"))
                .env_remove("PR_WATCH_DEV_HOME")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let hook: Value = json!({ "session_title": title });
            child
                .stdin
                .take()
                .unwrap()
                .write_all(hook.to_string().as_bytes())
                .unwrap();
            String::from_utf8_lossy(&child.wait_with_output().unwrap().stdout).into_owned()
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

const MODE_WORDS: &str = "Dev mode: away.";
const RECAP_WORDS: &str = "Dev mode: back to normal → recap away notes";

#[test]
fn every_prompt_while_away_carries_the_mode_line() {
    let h = hook::Home::new("away");
    h.mode("away");
    for _ in 0..2 {
        assert!(h.prompt("pr-watch-dev").contains(MODE_WORDS));
    }
}

#[test]
fn the_recap_goes_out_once_after_away() {
    let h = hook::Home::new("recap");
    h.mode("away");
    h.prompt("pr-watch-dev");
    h.mode("normal");
    let back = h.prompt("pr-watch-dev");
    assert!(
        back.contains(RECAP_WORDS) && !back.contains(MODE_WORDS),
        "{back}"
    );
    assert_eq!(h.prompt("pr-watch-dev"), "");
}

#[test]
fn normal_that_never_saw_away_says_nothing() {
    let h = hook::Home::new("normal");
    h.mode("normal");
    assert_eq!(h.prompt("pr-watch-dev"), "");
}

#[test]
fn another_session_gets_nothing_in_away_or_after() {
    let h = hook::Home::new("other");
    h.mode("away");
    assert_eq!(h.prompt("temp-worker-1"), "");
    h.prompt("pr-watch-dev");
    h.mode("normal");
    assert_eq!(h.prompt("temp-worker-1"), "");
}

#[test]
fn the_mode_line_comes_out_with_no_usage_log() {
    let h = hook::Home::new("nolog");
    h.mode("away");
    assert!(h.prompt("pr-watch-dev").contains(MODE_WORDS));
}

#[test]
fn agy_pre_invocation_emits_inject_steps_objects() {
    let h = hook::Home::new("agy-mode");
    h.mode("away");
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_prw-dev"))
        .args(["run", "chat-room"])
        .env("HOME", h.0.as_path())
        .env("PR_WATCH_TOOLS", h.0.join("dev"))
        .env_remove("PR_WATCH_DEV_HOME")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br#"{"conversationId":"c1","session_title":"pr-watch-dev","hookEventName":"PreInvocation"}"#,
        )
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let msg = v["injectSteps"][0]["systemMessage"]["systemMessage"]
        .as_str()
        .expect("injectSteps[0].systemMessage.systemMessage");
    assert!(msg.contains(MODE_WORDS), "{msg}");
}

#[test]
fn the_line_says_how_many_item_agents_fit() {
    let c = Case::new("chatroom-agents");
    c.reading(47.0, reset(), Value::Null);
    c.calibrate(10_000.0);
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), now()).unwrap();
    assert!(
        said.ends_with(" item agents: about 1 fit, 6.00 % each."),
        "{said}"
    );
}

#[test]
fn no_room_says_no_item_agent_fits() {
    let c = Case::new("chatroom-agents-none");
    c.reading(100.0, reset(), Value::Null);
    c.calibrate(10_000.0);
    let said = ChatRoom::words(&c.world(|| Ok(Value::Null)), now()).unwrap();
    assert!(
        said.ends_with(" item agents: none fit, 6.00 % each."),
        "{said}"
    );
}
