// A runner's row in the Runners card: whether you paused it, and the state word and colour it shows. The pause comes
// first (the maintainer, 2026-10-30, quiz "Queue all three (Recommended)"): the Pause stops the session now, so a
// paused runner is not finishing its item. One colour per meaning: green builds, amber is paused or stopping, grey waits.
use crate::read::text;
use crate::theme::Tone;
use serde_json::Value;

/// The runners' own pauses, by lane: the main runner's is queue
pub const LANES: [&str; 5] = ["queue", "bugs", "testfix", "tools", "rust"];

/// Whether the top Pause (all runners at once) is on
pub fn top_paused(r: &Value) -> bool {
    text(&r["pause"], "by") == "you"
}

/// Since when `lane`'s runner is paused by you: its own pause, else the top Pause. Some("") when no time is known
pub fn paused_by_you(r: &Value, lane: &str) -> Option<String> {
    let own = text(&r["lane_pauses"], lane);
    if !own.is_empty() {
        return Some(own.to_string());
    }
    top_paused(r).then(|| text(&r["pause"], "since").to_string())
}

/// Whether every runner is paused by you: the top Pause is on, or all five have their own
pub fn all_paused(r: &Value) -> bool {
    LANES.iter().all(|lane| paused_by_you(r, lane).is_some())
}

fn capital(s: &str) -> String {
    let mut words = s.to_string();
    words[..1].make_ascii_uppercase();
    words
}

/// A runner's state word, its tone, and whether a session of its own runs. `key` is the runner's key in the read (""
/// for the main one, whose read has no state word: its flags say stopping and restarting); `v` is its node
pub fn state(r: &Value, key: &str, v: &Value) -> (String, Tone, bool) {
    let lane = if key.is_empty() { "queue" } else { key };
    let flag = |name: &str| key.is_empty() && v[name].as_bool() == Some(true);
    let word = match text(v, "state") {
        "" if flag("stopping") => "stopping",
        "" if flag("restarting") => "restarting",
        s => s,
    };
    if v["running"].as_bool() != Some(true) {
        return ("Not running".into(), Tone::Warn, false);
    }
    if let Some(since) = paused_by_you(r, lane) {
        let words = if since.is_empty() { "Paused by you".to_string() } else { format!("Paused by you · {since}") };
        return (words, Tone::Warn, false);
    }
    match word {
        "stopping" | "restarting" => (capital(word), Tone::Warn, false),
        "building" | "shipping" | "running" => (capital(word), Tone::Good, word == "building"),
        "paused" => ("Waits for room".into(), Tone::Plain, false),
        _ if !text(&v["paused"], "until").is_empty() => ("Waits for room".into(), Tone::Plain, false),
        "" if key.is_empty() => ("Waiting for an item".into(), Tone::Plain, false),
        "" => ("Waiting".into(), Tone::Plain, false),
        s => (capital(s), Tone::Plain, false),
    }
}
