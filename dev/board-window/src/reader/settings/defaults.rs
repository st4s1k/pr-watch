use crate::reader::sources::{default_equal, through_equal, Pool, Step, Way, NEON};
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub(crate) const LANES: [(&str, &str); 5] = [
    ("", "app"),
    ("bugs", "bugs"),
    ("testfix", "tests"),
    ("tools", "tools"),
    ("refactor", "refactor"),
];
pub const JOBS: [(&str, &str, &str); 8] = [
    ("groom", "Groom", "plan"),
    ("dig", "Dig", "plan"),
    ("docsweep", "Docs sweep, release", "build"),
    ("docsfull", "Docs sweep, full", "build"),
    ("doctor", "Doctors", "plan"),
    ("triage", "Errors triage", "plan"),
    ("finder", "Refactor finder", "plan"),
    ("optimizer", "Optimizer", "plan"),
];
pub const JOB_SETTINGS: [(&str, &str, &str); 10] = [
    ("groom", "Groom", "plan"),
    ("dig", "Dig", "plan"),
    ("docsweep", "Docs sweep, release", "build"),
    ("docsfull", "Docs sweep, full", "build"),
    ("doctor", "Doctors", "plan"),
    ("triage", "Errors triage", "plan"),
    ("finder", "Refactor finder", "plan"),
    ("optimizer", "Optimizer", "plan"),
    ("retry", "Retry", "build"),
    ("queue-add", "Queue proposal", "plan"),
];
pub const TIMERS: [(&str, &str); 3] = [
    ("release", "Release cut"),
    ("tests", "Full suite"),
    ("systems", "Windows and Linux check"),
];
pub(super) const EFFORTS: [&str; 7] = [
    "default", "by-size", "low", "medium", "high", "xhigh", "max",
];
pub const JOB_EFFORTS: [&str; 6] = ["default", "low", "medium", "high", "xhigh", "max"];
pub const SIZE_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
pub const BY_SIZE: &str = "by-size";
pub type Known = Result<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SizeRow {
    pub size: &'static str,
    pub model: &'static str,
    pub effort: &'static str,
}

pub type SizeDefaults = [SizeRow];
pub const BY_SIZE_PLAN: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: "sonnet",
        effort: "medium",
    },
    SizeRow {
        size: "M",
        model: "opus",
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "opus",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: "fable",
        effort: "high",
    },
];
pub const BY_SIZE_BUILD: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: "sonnet",
        effort: "low",
    },
    SizeRow {
        size: "M",
        model: "sonnet",
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "sonnet",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: "opus",
        effort: "high",
    },
];
pub const BY_SIZE_REVIEW: [SizeRow; 3] = [
    SizeRow {
        size: "M",
        model: "opus",
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "opus",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: "fable",
        effort: "high",
    },
];
pub(super) const LANE_DEFAULTS: [(&str, [&str; 4]); 5] = [
    ("app", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("bugs", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("tests", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("tools", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
    ("refactor", [BY_SIZE, BY_SIZE, BY_SIZE, BY_SIZE]),
];
pub(super) const FILE: &str = "state/sessions.json";

pub fn review_model(m: &str) -> bool {
    let m = m.to_lowercase();
    !m.contains("sonnet") && !m.contains("haiku")
}

const GEMINI_SUBSCRIPTION_PLAN: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: NEON,
        effort: "low",
    },
    SizeRow {
        size: "M",
        model: NEON,
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: NEON,
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: NEON,
        effort: "xhigh",
    },
];
const GEMINI_SUBSCRIPTION_BUILD: [SizeRow; 4] = [
    SizeRow {
        size: "S",
        model: NEON,
        effort: "low",
    },
    SizeRow {
        size: "M",
        model: NEON,
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: "gemini-pro-orchestrator-neon",
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: NEON,
        effort: "high",
    },
];
const GEMINI_SUBSCRIPTION_REVIEW: [SizeRow; 3] = [
    SizeRow {
        size: "M",
        model: NEON,
        effort: "medium",
    },
    SizeRow {
        size: "L",
        model: NEON,
        effort: "high",
    },
    SizeRow {
        size: "XL",
        model: NEON,
        effort: "xhigh",
    },
];

pub fn by_size_defaults(stage: &str) -> &'static SizeDefaults {
    match stage {
        "plan" => &BY_SIZE_PLAN,
        "build" => &BY_SIZE_BUILD,
        _ => &BY_SIZE_REVIEW,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceCell {
    pub size: &'static str,
    pub model: String,
    pub effort: String,
}

pub type SourceCells = Vec<SourceCell>;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stage {
    pub model: Known,
    pub effort: Known,
}

pub fn agy_claude_model(alias: &str) -> &str {
    match alias {
        "sonnet" => "claude-sonnet-5-5",
        "opus" | "fable" => "claude-opus-5-5",
        other => other,
    }
}

pub fn agy_claude_effort(effort: &str) -> &str {
    match effort {
        "default" | "max" => "high",
        other => other,
    }
}

pub fn source_defaults(word: &str, stage: &str) -> SourceCells {
    let own = |rows: &SizeDefaults| -> SourceCells {
        rows.iter()
            .map(|row| SourceCell {
                size: row.size,
                model: row.model.to_string(),
                effort: row.effort.to_string(),
            })
            .collect()
    };
    match Step::parse(word) {
        Some(Step::Agy(Pool::Claude, _)) => by_size_defaults(stage)
            .iter()
            .map(|row| SourceCell {
                size: row.size,
                model: agy_claude_model(row.model).to_string(),
                effort: agy_claude_effort(row.effort).to_string(),
            })
            .collect(),
        Some(Step::Agy(Pool::Gemini, Way::Subscription)) => own(match stage {
            "plan" => &GEMINI_SUBSCRIPTION_PLAN,
            "build" => &GEMINI_SUBSCRIPTION_BUILD,
            _ => &GEMINI_SUBSCRIPTION_REVIEW,
        }),
        Some(Step::Agy(Pool::Gemini, Way::Api)) => by_size_defaults(stage)
            .iter()
            .map(|row| {
                let (model, effort) = through_equal(&default_equal(), row.model, row.effort);
                SourceCell {
                    size: row.size,
                    model,
                    effort,
                }
            })
            .collect(),
        _ => own(by_size_defaults(stage)),
    }
}

pub(super) fn is_gemini(word: &str) -> bool {
    matches!(Step::parse(word), Some(Step::Agy(Pool::Gemini, _)))
}

pub(crate) fn cell_model(stage: &str, m: &str) -> bool {
    model_ok(m) && m != BY_SIZE && (stage != "review" || review_model(m))
}

pub(crate) fn model_ok(m: &str) -> bool {
    (1..=40).contains(&m.len())
        && m.chars()
            .all(|c| c.is_ascii_alphanumeric() || "._[]-".contains(c))
}

pub(super) fn shown(v: &Value) -> String {
    v.as_str().map_or(v.to_string(), String::from)
}

pub(super) fn field<'a>(one: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    one.get(key).filter(|v| !v.is_null())
}

pub(super) fn known(
    one: &Map<String, Value>,
    key: &str,
    who: &str,
    ok: impl Fn(&str) -> bool,
    default: &str,
) -> Result<String, Error> {
    let Some(v) = field(one, key) else {
        return Ok(default.into());
    };
    match v.as_str().filter(|s| ok(s)) {
        Some(s) => Ok(s.into()),
        None => Err(Error::Unread(format!(
            "{FILE}: {who} \"{}\" is not {}",
            shown(v),
            if key == "model" {
                "a model name"
            } else {
                "an effort"
            }
        ))),
    }
}
