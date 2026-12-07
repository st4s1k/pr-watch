use super::buildcosts;
use super::sources::{Pool, Step, Way};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum CostUnit {
    #[default]
    ClaudeWeekPct,
    Dollars,
    QuotaPct,
    Tokens,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Estimate {
    pub source: Step,
    pub unit: CostUnit,
    pub value: Option<f64>,
    #[serde(default)]
    pub has_fallback: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SourceTotal {
    pub source: Step,
    pub value: String,
    pub what: String,
}

impl Estimate {
    pub fn unit_of(step: Step, has_quota_pct: bool) -> CostUnit {
        match step {
            Step::Subscription => CostUnit::ClaudeWeekPct,
            Step::Api | Step::Agy(_, Way::Api) => CostUnit::Dollars,
            Step::Agy(_, Way::Subscription) if has_quota_pct => CostUnit::QuotaPct,
            Step::Agy(_, Way::Subscription) => CostUnit::Tokens,
        }
    }

    pub fn whole_or_tenth(value: f64) -> String {
        let rounded = buildcosts::round(value, 1);
        if (rounded - rounded.round()).abs() < 1e-9 {
            format!("{:.0}", rounded.round())
        } else {
            format!("{rounded:.1}")
        }
    }

    pub fn format_tokens(millions: f64) -> String {
        let tokens = millions * 1_000_000.0;
        if tokens < 1000.0 {
            format!("{:.0} tokens", tokens.round())
        } else if tokens < 1_000_000.0 {
            format!("{:.0}k tokens", (tokens / 1000.0).round())
        } else {
            format!("{:.1}M tokens", tokens / 1_000_000.0)
        }
    }

    pub fn family_name(step: Step) -> &'static str {
        match step {
            Step::Agy(Pool::Claude, _) => "Claude",
            _ => "Gemini",
        }
    }

    pub fn short(&self) -> String {
        let Some(v) = self.value else {
            return format!("no estimate on {} yet", self.source.short_name());
        };
        match self.unit {
            CostUnit::ClaudeWeekPct => {
                if v < 0.1 {
                    "under 0.1 % Claude week".to_string()
                } else {
                    format!("~{v:.1} % Claude week")
                }
            }
            CostUnit::Dollars => format!("~${v:.2}"),
            CostUnit::QuotaPct => {
                format!(
                    "~{} % {} quota",
                    Self::whole_or_tenth(v),
                    Self::family_name(self.source)
                )
            }
            CostUnit::Tokens => {
                format!(
                    "~{} on {}",
                    Self::format_tokens(v),
                    self.source.short_name()
                )
            }
        }
    }

    pub fn hover(&self) -> Option<String> {
        self.has_fallback.then(|| {
            format!(
                "Estimate for {}. If it rests when the build starts, a later source runs it and this number is for another source.",
                self.source.short_name()
            )
        })
    }
}
