use super::ends::Ends;
use super::reset::Reset;
use super::Settings;
use crate::reader::agy::AgyCatalog;
use jiff::Timestamp;
use regex::Regex;
use std::sync::LazyLock;

const REST: i64 = 3600;
pub const SETTINGS: &str = r#"{"modelProvider":"gemini"}"#;

/// A session that stopped partway on Antigravity goes on as a Claude session with these words before its prompt
pub const AGY_GOES_ON: &str =
    "A first session stopped partway: look at the folder's state, then go on.";

static REFUSAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^AGY_ERROR:)|(?:\b(?:sign(?:ed)?|log(?:ged)?) ?in\b)|(?:\bunauthenticated\b)",
    )
    .expect("a fixed pattern")
});
static WAIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:in|after)\s+([0-9])").expect("a fixed pattern"));

/// A runner session on Antigravity: its model, its arguments, how a refusal reads and when to try again
pub struct Agy;

impl Agy {
    pub fn is_gemini(model: &str) -> bool {
        model.starts_with("gemini-")
    }

    /// A model a paid Gemini API key offers: a Gemini one, but never an Orchestrator
    pub fn offered(model: &str) -> bool {
        Self::is_gemini(model) && !model.contains("orchestrator")
    }

    /// Its effort: the setting's own when `cat` lists it for `agy_model`, else low, medium or high, else high
    pub fn effort<'a>(agy_model: &str, s: &'a Settings, cat: &AgyCatalog) -> &'a str {
        if cat.has_effort(agy_model, &s.effort)
            || matches!(s.effort.as_str(), "low" | "medium" | "high")
        {
            &s.effort
        } else {
            "high"
        }
    }

    /// agy's arguments: the prompt, the conversation to go on in, no approvals, no slash commands, the stream, the Gemini API
    /// provider for this call alone, the model by its whole name and its effort apart (checked 2026-11-08: `--model
    /// gemini-3.8-flash --effort low` ran). No `--effort` for a model `cat` lists with no efforts
    pub fn args(
        prompt: &str,
        conversation: &str,
        model: &str,
        s: &Settings,
        cat: &AgyCatalog,
    ) -> Vec<String> {
        let mut args = vec!["-p".to_string(), prompt.to_string()];
        if !conversation.is_empty() {
            args.extend(["--conversation".to_string(), conversation.to_string()]);
        }
        args.extend(
            [
                "--dangerously-skip-permissions",
                "--disable-slash-commands",
                "--output-format",
                "stream-json",
                "--settings",
                SETTINGS,
                "--model",
            ]
            .map(String::from),
        );
        let takes_effort = cat
            .efforts_of(model)
            .is_none_or(|efforts| !efforts.is_empty());
        let effort = Self::effort(model, s, cat);
        args.push(model.to_string());
        if takes_effort {
            args.extend(["--effort", effort].map(String::from));
        }
        args
    }

    pub fn refusal_line(err: &str) -> String {
        Ends::split_lines(err)
            .into_iter()
            .rev()
            .take(5)
            .find(|l| REFUSAL.is_match(l))
            .unwrap_or("")
            .to_string()
    }

    pub fn refused(err: &str) -> bool {
        !Self::refusal_line(err).is_empty()
    }

    pub fn refusal_why(line: &str) -> &'static str {
        let line = line.to_lowercase();
        let says = |words: &[&str]| words.iter().any(|word| line.contains(word));
        if says(&[r#""error_code":402"#, "prepay", "failed_precondition"]) {
            "billing"
        } else if says(&[r#""error_code":429"#, "resource_exhausted"]) {
            "rate limit"
        } else {
            ""
        }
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
            let Ok(count) = rest[..digits].parse::<i64>() else {
                return left;
            };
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

    pub fn refusal_until(line: &str, now: Timestamp) -> i64 {
        let left = WAIT
            .captures(line)
            .and_then(|m| m.get(1))
            .map_or(0, |first| Self::wait_named(&line[first.start()..]));
        if left > 0 {
            return Self::seconds_of(now) + left;
        }
        Reset::of(line, now).map_or(Self::seconds_of(now) + REST, |clock| {
            Self::seconds_of(clock.at)
        })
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
