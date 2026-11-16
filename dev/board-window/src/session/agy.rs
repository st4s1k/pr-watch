// A runner session on Antigravity (the maintainer, 2026-10-30: "I don't want any approvals blocking work"; they were
// runner/ts/agy.ts and antigravity.mjs): agy -p, the Claude models and Gemini 4 Argon of the Google AI Pro plan, on a quota of
// its own that never counts in the Claude week. What it starts with (its model id, its arguments), how a refusal reads, when
// to try again. Its state files (the master switch antigravity.on, antigravity-until and antigravity-misses) are in pool.rs.
// The words of a real refusal (2026-10-30): board-window/fixtures/agy-refused-stderr.txt.
use super::ends::Ends;
use super::pool::Pool;
use super::reset::Reset;
use super::Settings;
use crate::reader::agy::AgyCatalog;
use jiff::Timestamp;
use regex::Regex;
use std::sync::LazyLock;

const REST: i64 = 5 * 3600; // seconds of rest when the refusal names no time

/// A session that stopped partway on Antigravity goes on as a Claude session with these words before its prompt
pub const AGY_GOES_ON: &str = "A first session stopped partway: look at the folder's state, then go on.";

pub const ARGON: &str = "gemini-4-argon";

/// Under this % left a pool is skipped (the maintainer, 2026-11-04: "ok" to skipping Argon under 10 % left and showing the percent)
pub const TOO_LOW: u8 = 10;

static REFUSAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:^AGY_ERROR:)|(?:\b(?:sign(?:ed)?|log(?:ged)?) ?in\b)|(?:\bunauthenticated\b)").expect("a fixed pattern"));
static WAIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:in|after)\s+([0-9])").expect("a fixed pattern"));

/// A runner session on Antigravity: its model, its arguments, how a refusal reads and when to try again
pub struct Agy;

impl Agy {
    pub fn is_gemini(model: &str) -> bool {
        model.starts_with("gemini-")
    }

    /// A model Claude Code does not have: a Gemini one, or one agy lists under a name that is not a Claude id (GPT-OSS)
    pub fn not_claudes(model: &str, cat: &AgyCatalog) -> bool {
        Self::is_gemini(model) || (cat.name_of(model).is_some() && !model.starts_with("claude-"))
    }

    /// agy's model: Argon for the Gemini pool, the settings' Gemini model for the Flash pool; else "fable" in the lane's model is
    /// Fable 5.2 (agy has none: a Fable stage never goes there, the id stays honest), "opus" Opus 5.5, any other Sonnet 5.5
    pub fn name(s: &Settings, pool: Pool) -> String {
        match pool {
            Pool::Gemini => ARGON.to_string(),
            Pool::Flash => s.model.clone(),
            Pool::Claude if s.model.contains("fable") => "claude-fable-5-2".to_string(),
            Pool::Claude => format!("claude-{}-5-5", if s.model.contains("opus") { "opus" } else { "sonnet" }),
        }
    }

    /// Its effort: low, medium or high (agy has no id above high)
    pub fn effort(s: &Settings) -> &str {
        if matches!(s.effort.as_str(), "low" | "medium" | "high") { &s.effort } else { "high" }
    }

    /// agy's arguments: the prompt, the conversation to go on in, no approvals, no slash commands, the stream, the model by its
    /// whole name and its effort apart (checked 2026-11-08: `--model gemini-3.8-flash --effort low` ran). No `--effort` for a
    /// model `cat` lists with no efforts
    pub fn args(prompt: &str, conversation: &str, s: &Settings, pool: Pool, cat: &AgyCatalog) -> Vec<String> {
        let mut args = vec!["-p".to_string(), prompt.to_string()];
        if !conversation.is_empty() {
            args.extend(["--conversation".to_string(), conversation.to_string()]);
        }
        args.extend(["--dangerously-skip-permissions", "--disable-slash-commands", "--output-format", "stream-json", "--model"].map(String::from));
        let name = Self::name(s, pool);
        let takes_effort = cat.efforts_of(&name).is_none_or(|efforts| !efforts.is_empty());
        args.push(name);
        if takes_effort {
            args.extend(["--effort", Self::effort(s)].map(String::from));
        }
        args
    }

    /// agy gave up: an "AGY_ERROR:" line (a model or API failure, the quota the usual one) or a sign-in line, in the last 5 lines
    /// of its stderr; "" when it did not
    pub fn refusal_line(err: &str) -> String {
        Ends::split_lines(err).into_iter().rev().take(5).find(|l| REFUSAL.is_match(l)).unwrap_or("").to_string()
    }

    pub fn refused(err: &str) -> bool {
        !Self::refusal_line(err).is_empty()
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
        let left = WAIT.captures(line).and_then(|m| m.get(1)).map_or(0, |first| Self::wait_named(&line[first.start()..]));
        if left > 0 {
            return Self::seconds_of(now) + left;
        }
        Reset::of(line, now).map_or(Self::seconds_of(now) + REST, |clock| Self::seconds_of(clock.at))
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
}
