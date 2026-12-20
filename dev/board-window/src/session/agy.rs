use super::ends::Ends;
use super::reset::Reset;
use super::Settings;
use crate::reader::agy::AgyCatalog;
use crate::reader::sources::{Pool, Step, Way};
use jiff::Timestamp;
use num_traits::ToPrimitive;
use prw_core::cli::headless::Headless;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::LazyLock;

const REST: i64 = 3600;
pub const DEAF_REST: i64 = 600;
pub const MOST_DEAF_RETRIES: u32 = 2;

pub struct Orchestrator {
    pub id: &'static str,
    pub planner: &'static str,
    pub executor: &'static str,
    pub efforts: &'static [&'static str],
}

pub const ORCHESTRATORS: [Orchestrator; 2] = [
    Orchestrator {
        id: "gemini-pro-orchestrator-neon",
        planner: "Gemini 4 Neon",
        executor: "Gemini 4 Hydrogen",
        efforts: &["low", "medium", "high", "xhigh"],
    },
    Orchestrator {
        id: "gemini-pro-orchestrator",
        planner: "Gemini 4 Carbon",
        executor: "Gemini 4 Hydrogen",
        efforts: &["low", "medium", "high"],
    },
];

impl Orchestrator {
    fn label_of(&self, effort: &str) -> &'static str {
        let level = if self.efforts.contains(&effort) {
            effort
        } else if effort == "max" {
            self.efforts.last().copied().unwrap_or("high")
        } else {
            "high"
        };
        match level {
            "low" => "Low",
            "medium" => "Medium",
            "xhigh" => "XHigh",
            _ => "High",
        }
    }
}

pub const AGY_GOES_ON: &str =
    "A first session stopped partway: look at the folder's state, then go on.";

static SIGN_IN: LazyLock<&'static Regex> = LazyLock::new(|| {
    lazy_regex::regex!(r"(?i)(?:\b(?:sign(?:ed)?|log(?:ged)?) ?in\b)|(?:\bunauthenticated\b)")
});
static CODE_TEXT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)(?:\(code\s+(\d+)\)|\berror\s+(\d+)\b)"));
static WAIT: LazyLock<&'static Regex> =
    LazyLock::new(|| lazy_regex::regex!(r"(?i)\b(?:in|after)\s+([0-9])"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServerError {
    pub code: Option<u16>,
}

impl ServerError {
    pub fn log_line(self, label: &str) -> String {
        match self.code {
            Some(code) => format!(
                "  {label} session ended with an error of the server ({code}): it is tried again"
            ),
            None => {
                format!("  {label} session ended with an error of the server: it is tried again")
            }
        }
    }
}

pub struct Agy;

impl Agy {
    pub fn is_gemini(model: &str) -> bool {
        model.starts_with("gemini-")
    }

    pub fn on_key(step: &Step) -> bool {
        *step == Step::Agy(Pool::Gemini, Way::Api)
    }

    pub fn bin(step: &Step) -> &'static str {
        if Self::on_key(step) {
            "agy-key"
        } else {
            "agy"
        }
    }

    pub fn orchestrator(model: &str) -> Option<&'static Orchestrator> {
        ORCHESTRATORS.iter().find(|o| o.id == model)
    }

    pub fn offered(model: &str) -> bool {
        (!model.contains("orchestrator") || Self::orchestrator(model).is_some())
            && Pool::of_model(model).is_some()
    }

    pub fn orchestrator_settings(model: &str, effort: &str) -> Option<Value> {
        let o = Self::orchestrator(model)?;
        let label = o.label_of(effort);
        Some(json!({
            "planner": format!("{} ({label})", o.planner),
            "executor": format!("{} ({label})", o.executor),
        }))
    }

    pub fn settings_of(step: &Step, model: &str, effort: &str) -> Option<String> {
        let mut all = serde_json::Map::new();
        if Self::on_key(step) {
            all.insert("modelProvider".into(), json!("gemini"));
        }
        if let Some(orchestrator) = Self::orchestrator_settings(model, effort) {
            all.insert("orchestrator".into(), orchestrator);
        }
        (!all.is_empty()).then(|| Value::Object(all).to_string())
    }

    pub fn effort<'a>(agy_model: &str, s: &'a Settings, cat: &AgyCatalog) -> &'a str {
        if cat.has_effort(agy_model, &s.effort)
            || matches!(s.effort.as_str(), "low" | "medium" | "high")
        {
            &s.effort
        } else {
            "high"
        }
    }

    pub fn args(
        conversation: &str,
        model: &str,
        s: &Settings,
        cat: &AgyCatalog,
        step: &Step,
        guard_dir: &str,
    ) -> Vec<String> {
        let effort = Self::effort(model, s, cat);
        let takes_effort = Self::orchestrator(model).is_none()
            && cat
                .efforts_of(model)
                .is_none_or(|efforts| !efforts.is_empty());
        step.cli()
            .provider()
            .command(&prw_core::cli::runcommand::RunCommand::Headless(
                &Headless {
                    conversation: conversation.to_string(),
                    model: model.to_string(),
                    effort: effort.to_string(),
                    include_effort: takes_effort,
                    settings: Self::settings_of(step, model, &s.effort).unwrap_or_default(),
                    add_dir: guard_dir.to_string(),
                    ..Headless::default()
                },
            ))
    }

    fn agy_error_body(line: &str) -> Option<&str> {
        let prefix = line.get(..10)?;
        prefix
            .eq_ignore_ascii_case("AGY_ERROR:")
            .then(|| line[10..].trim())
    }

    pub fn error_code(line: &str) -> Option<u16> {
        if let Some(body) = Self::agy_error_body(line) {
            if let Ok(value) = serde_json::from_str::<Value>(body) {
                if let Some(code) = value
                    .get("error_code")
                    .and_then(Value::as_u64)
                    .and_then(|n| u16::try_from(n).ok())
                {
                    return Some(code);
                }
            }
        }
        let caps = CODE_TEXT.captures(line)?;
        let digits = caps.get(1).or_else(|| caps.get(2))?;
        digits.as_str().parse().ok()
    }

    fn is_refusal_line(line: &str) -> bool {
        if SIGN_IN.is_match(line) {
            return true;
        }
        if Self::agy_error_body(line).is_none() {
            return false;
        }
        if matches!(Self::error_code(line), Some(401 | 402 | 403 | 429)) {
            return true;
        }
        let lower = line.to_lowercase();
        ["resource_exhausted", "prepay", "failed_precondition"]
            .iter()
            .any(|word| lower.contains(word))
    }

    pub fn refusal_line(err: &str) -> String {
        Ends::split_lines(err)
            .into_iter()
            .rev()
            .take(5)
            .find(|l| Self::is_refusal_line(l))
            .unwrap_or("")
            .to_string()
    }

    pub fn refused(err: &str) -> bool {
        !Self::refusal_line(err).is_empty()
    }

    pub fn has_error(err: &str) -> bool {
        Ends::split_lines(err)
            .into_iter()
            .any(|l| Self::agy_error_body(l).is_some())
    }

    pub fn server_error(err: &str) -> Option<ServerError> {
        let line = Ends::split_lines(err)
            .into_iter()
            .rev()
            .take(5)
            .find(|l| Self::agy_error_body(l).is_some() && !Self::is_refusal_line(l))?;
        Some(ServerError {
            code: Self::error_code(line),
        })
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
                return left;
            }
            left += count * unit;
            rest = after[1..].trim_start();
        }
    }

    fn seconds_of(at: Timestamp) -> i64 {
        (at.as_millisecond() + 500).div_euclid(1000)
    }

    pub fn deaf_until(now: Timestamp) -> i64 {
        Self::seconds_of(now) + DEAF_REST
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

    pub fn tokens_line(tokens: u64) -> String {
        if tokens < 1000 {
            return format!("Antigravity {tokens} tokens");
        }
        if tokens % 1000 == 250 {
            return format!("Antigravity {}.3k tokens", tokens / 1000);
        }
        format!(
            "Antigravity {:.1}k tokens",
            tokens.to_f64().unwrap_or_default() / 1000.0
        )
    }
}
