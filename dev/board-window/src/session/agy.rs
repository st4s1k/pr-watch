// A runner session on Antigravity (the maintainer, 2026-10-30: "I don't want any approvals blocking work"; they were
// runner/ts/agy.ts and antigravity.mjs): agy -p, the Claude models and Gemini 4 Argon of the Google AI Pro plan, on a quota of
// its own that never counts in the Claude week. What it starts with (its model id, its arguments), how a refusal reads, when
// to try again, and its files in state/: the master switch antigravity.on, antigravity-until (the seconds since 1970 a pool
// rests until after a refusal) and antigravity-misses (the sessions in a row that ended with no result and no refusal: two
// count as a refusal). The words of a real refusal (2026-10-30): board-window/fixtures/agy-refused-stderr.txt.
use super::ends::{reset_of, split_lines};
use super::Settings;
use crate::reader::agy::AgyCatalog;
use crate::reader::quota::{parse, Span};
use jiff::Timestamp;
use regex::Regex;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::UNIX_EPOCH;

const REST: i64 = 5 * 3600; // seconds of rest when the refusal names no time

/// A session that stopped partway on Antigravity goes on as a Claude session with these words before its prompt
pub const AGY_GOES_ON: &str = "A first session stopped partway: look at the folder's state, then go on.";

/// Antigravity's quota pools, each with its own refusal wait. A build or fix session tries Antigravity's Claude first, then
/// Gemini 4 Argon, then the Claude Code subscription (the maintainer, 2026-11-04: "agy claude -> agy argon -> claude code
/// subscription"); the docs sweep and the errors triage go to the Flash pool alone, then the subscription, when the model in
/// their settings is a Gemini one (2026-11-08); every other session only the Claude pool, then the subscription
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pool {
    Claude,
    Gemini,
    Flash,
}

impl Pool {
    pub const ALL: [Pool; 3] = [Pool::Claude, Pool::Gemini, Pool::Flash];

    /// Its word in a state file's name
    fn key(self) -> &'static str {
        match self {
            Pool::Claude => "claude",
            Pool::Gemini => "gemini",
            Pool::Flash => "flash",
        }
    }

    /// The family the quota read names it by
    pub fn family(self) -> &'static str {
        match self {
            Pool::Claude => "Claude and GPT models",
            Pool::Gemini => "Gemini 4 Argon",
            Pool::Flash => "Gemini Models",
        }
    }
}

pub fn is_gemini(model: &str) -> bool {
    model.starts_with("gemini-")
}

/// A model Claude Code does not have: a Gemini one, or one agy lists under a name that is not a Claude id (GPT-OSS)
pub fn not_claudes(model: &str, cat: &AgyCatalog) -> bool {
    is_gemini(model) || (cat.name_of(model).is_some() && !model.starts_with("claude-"))
}

pub fn is_fable(model: &str) -> bool {
    model.to_lowercase().contains("fable")
}

/// The pools a session of that label tries in turn; `s`: its settings (a Gemini model there picks the Flash pool)
pub fn pools_of(label: &str, s: Option<&Settings>) -> Vec<Pool> {
    match label {
        "build" | "fix" => vec![Pool::Claude, Pool::Gemini],
        "docsweep" | "triage" if s.is_some_and(|s| is_gemini(&s.model)) => vec![Pool::Flash],
        _ => vec![Pool::Claude],
    }
}

pub const ARGON: &str = "gemini-4-argon";

/// What a pool is called in the log and in the message (2026-11-04: "Antigravity refused" did not say which pool)
pub fn pool_name(pool: Pool) -> &'static str {
    match pool {
        Pool::Gemini => "Antigravity's Argon",
        Pool::Flash => "Antigravity's Flash",
        Pool::Claude => "Antigravity's Claude models",
    }
}

/// agy's model: Argon for the Gemini pool, the settings' Gemini model for the Flash pool; else "fable" in the lane's model is
/// Fable 5.2 (agy has none: a Fable stage never goes there, the id stays honest), "opus" Opus 5.5, any other Sonnet 5.5
pub fn agy_name(s: &Settings, pool: Pool) -> String {
    match pool {
        Pool::Gemini => ARGON.to_string(),
        Pool::Flash => s.model.clone(),
        Pool::Claude if s.model.contains("fable") => "claude-fable-5-2".to_string(),
        Pool::Claude => format!("claude-{}-5-5", if s.model.contains("opus") { "opus" } else { "sonnet" }),
    }
}

/// Its effort: low, medium or high (agy has no id above high)
pub fn agy_effort(s: &Settings) -> &str {
    if matches!(s.effort.as_str(), "low" | "medium" | "high") { &s.effort } else { "high" }
}

/// agy's arguments: the prompt, the conversation to go on in, no approvals, no slash commands, the stream, the model by its
/// whole name and its effort apart (checked 2026-11-08: `--model gemini-3.8-flash --effort low` ran). No `--effort` for a
/// model `cat` lists with no efforts
pub fn agy_args(prompt: &str, conversation: &str, s: &Settings, pool: Pool, cat: &AgyCatalog) -> Vec<String> {
    let mut args = vec!["-p".to_string(), prompt.to_string()];
    if !conversation.is_empty() {
        args.extend(["--conversation".to_string(), conversation.to_string()]);
    }
    args.extend(["--dangerously-skip-permissions", "--disable-slash-commands", "--output-format", "stream-json", "--model"].map(String::from));
    let name = agy_name(s, pool);
    let takes_effort = cat.efforts_of(&name).is_none_or(|efforts| !efforts.is_empty());
    args.push(name);
    if takes_effort {
        args.extend(["--effort", agy_effort(s)].map(String::from));
    }
    args
}

static REFUSAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^AGY_ERROR:)|(?:\b(?:sign(?:ed)?|log(?:ged)?) ?in\b)|(?:\bunauthenticated\b)").expect("a fixed pattern"));
static WAIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:in|after)\s+([0-9])").expect("a fixed pattern"));

/// agy gave up: an "AGY_ERROR:" line (a model or API failure, the quota the usual one) or a sign-in line, in the last 5 lines
/// of its stderr; "" when it did not
pub fn refusal_line(err: &str) -> String {
    split_lines(err).into_iter().rev().take(5).find(|l| REFUSAL.is_match(l)).unwrap_or("").to_string()
}

pub fn refused(err: &str) -> bool {
    !refusal_line(err).is_empty()
}

/// The seconds in each "2h", "49m", "28s" at the start of `text`, one after the other ("500ms" is none: no minutes)
fn wait_named(text: &str) -> i64 {
    let (mut rest, mut left) = (text, 0);
    loop {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let after = rest[digits..].trim_start();
        let mut letters = after.chars();
        let unit = match letters.next().map(|c| c.to_ascii_lowercase()) {
            Some('h') => 3600,
            Some('m') => 60,
            Some('s') => 1,
            _ => return left,
        };
        let Ok(count) = rest[..digits].parse::<i64>() else { return left };
        if letters.next().is_some_and(|c| c.is_ascii_alphabetic()) {
            return left; // "ms", "min": no unit of ours
        }
        left += count * unit;
        rest = after[1..].trim_start();
    }
}

/// The moment in whole seconds since 1970, to the nearest
fn seconds_of(at: Timestamp) -> i64 {
    (at.as_millisecond() + 500).div_euclid(1000)
}

/// When Antigravity is tried again, in seconds since 1970: the wait the refusal names ("Resets in 2h49m28s", "in 2h 30m",
/// "after 3h58m"), a clock time ("resets 21:40"), else 5 hours
pub fn refusal_until(line: &str, now: Timestamp) -> i64 {
    let left = WAIT.captures(line).and_then(|m| m.get(1)).map_or(0, |first| wait_named(&line[first.start()..]));
    if left > 0 {
        return seconds_of(now) + left;
    }
    reset_of(line, now).map_or(seconds_of(now) + REST, |clock| seconds_of(clock.at))
}

/// Under this % left a pool is skipped (the maintainer, 2026-11-04: "ok" to skipping Argon under 10 % left and showing the percent)
pub const TOO_LOW: u8 = 10;

/// A pool's limit with the least left: its %, "the week" or "the five hours", and its refill (seconds since 1970)
#[derive(Clone, Debug, PartialEq)]
pub struct Quota {
    pub percent: u8,
    pub of: String,
    pub until: i64,
}

/// The last quota read (state/.progress-quota.json, the devboard's `agy /usage`): the pool's limit with the least left; none
/// when the read is older than 15 minutes, has no line for the pool or only "disabled" ones (the 429 refusal still catches those)
pub fn quota_of(json: &str, pool: Pool, now: Timestamp) -> Option<Quota> {
    let read: Value = serde_json::from_str(json).ok()?;
    let at = read["at"].as_f64()?;
    if now.as_millisecond() as f64 / 1000.0 - at > 15.0 * 60.0 {
        return None;
    }
    let mut low: Option<Quota> = None;
    for limit in parse(read["out"].as_str().unwrap_or("")).into_iter().flatten() {
        let (Some(percent), Some(until)) = (limit.left, limit.refill) else { continue };
        if limit.family != pool.family() || low.as_ref().is_some_and(|l| percent >= l.percent) {
            continue;
        }
        let of = if limit.span == Span::FiveHours { "the five hours" } else { "the week" };
        low = Some(Quota { percent, of: of.to_string(), until });
    }
    low
}

/// What the session line says of the run's size, from the result's total tokens: "Antigravity 8.6k tokens"
pub fn tokens_line(tokens: u64) -> String {
    if tokens < 1000 {
        return format!("Antigravity {tokens} tokens");
    }
    if tokens % 1000 == 250 {
        return format!("Antigravity {}.3k tokens", tokens / 1000); // a half goes up, as node's toFixed said it
    }
    format!("Antigravity {:.1}k tokens", tokens as f64 / 1000.0)
}

/// `name`'s file in state/; a pool's other than Claude's has its name before its last word (antigravity-gemini-until)
fn file(state: &Path, name: &str, pool: Pool) -> PathBuf {
    if pool == Pool::Claude { state.join(name) } else { state.join(name.replace("antigravity-", &format!("antigravity-{}-", pool.key()))) }
}

/// The file that says until when a pool rests after a refusal
pub fn wait_file(state: &Path, pool: Pool) -> PathBuf {
    file(state, "antigravity-until", pool)
}

/// The number a state file holds: 0 when it holds none, nothing when the file is not there
fn number_in(path: &Path) -> Option<i64> {
    fs::read_to_string(path).ok().map(|text| text.trim().parse::<f64>().map_or(0, |n| n as i64))
}

/// A wait of `pool` still ahead that the devboard's last quota read (under 15 minutes old, newer than the wait) shows over: the
/// pool has more than 0 % left. The wait file is removed. The devboard does the same after each read (stalewait.rs), but only
/// while it is open (2026-11-07: Argon at 100 % stayed off for a day)
fn stale_wait(state: &Path, now: Timestamp, pool: Pool) -> bool {
    let Ok(text) = fs::read_to_string(state.join(".progress-quota.json")) else { return false };
    let Some(q) = quota_of(&text, pool, now) else { return false };
    let wait = wait_file(state, pool);
    let written = fs::metadata(&wait).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    let read_at = serde_json::from_str::<Value>(&text).ok().and_then(|v| v["at"].as_f64()).unwrap_or(0.0);
    if q.percent == 0 || written.is_none_or(|w| w.as_secs_f64() >= read_at) {
        return false;
    }
    fs::remove_file(wait).is_ok()
}

/// The switch is on and no wait of `pool` runs at `now`
pub fn agy_ready(state: &Path, now: Timestamp, pool: Pool) -> bool {
    if !state.join("antigravity.on").exists() {
        return false;
    }
    match number_in(&wait_file(state, pool)) {
        Some(until) => until * 1000 <= now.as_millisecond() || stale_wait(state, now, pool),
        None => true, // no wait file
    }
}

/// `pool` rests until `until` (seconds since 1970), the later of that and a wait already there; true when no wait was ahead
/// before (the one that says it)
pub fn rest(state: &Path, until: i64, now: Timestamp, pool: Pool) -> bool {
    let wait = wait_file(state, pool);
    let before = number_in(&wait).unwrap_or(0);
    let _ = fs::write(wait, format!("{}\n", before.max(until)));
    no_miss(state, pool);
    before * 1000 <= now.as_millisecond()
}

/// One more session in a row that ended with no result and no refusal: the count so far
pub fn missed(state: &Path, pool: Pool) -> u32 {
    let misses = file(state, "antigravity-misses", pool);
    let count = number_in(&misses).unwrap_or(0).max(0) as u32 + 1;
    let _ = fs::write(misses, format!("{count}\n"));
    count
}

/// A session on Antigravity answered: the run of misses ends
pub fn no_miss(state: &Path, pool: Pool) {
    let _ = fs::remove_file(file(state, "antigravity-misses", pool));
}
