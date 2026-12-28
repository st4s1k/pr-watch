use serde_json::Value;

use super::modeldefault::ModelDefault;
use super::models::Models;
use super::providererror::ProviderError;
use super::runson::RunsOn;
use super::usagebucket::UsageBucket;
use super::usagegroup::UsageGroup;

pub(crate) struct AgyUsage;

impl AgyUsage {
    pub(crate) const POOLS: &'static [&'static str] = &["agy-gemini", "agy-claude"];

    pub(crate) fn parse_json(raw: &str) -> Result<Vec<UsageGroup>, ProviderError> {
        let parsed: Value = serde_json::from_str(raw)
            .map_err(|why| ProviderError::Failed(format!("bad agy usage json: {why}")))?;
        let groups = parsed["command"]["data"]["groups"]
            .as_array()
            .ok_or_else(|| ProviderError::Failed("agy usage json has no groups".to_string()))?;
        groups
            .iter()
            .map(|group| {
                Ok(UsageGroup {
                    name: group["name"].as_str().unwrap_or_default().to_string(),
                    description: group["description"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    buckets: group["buckets"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|bucket| {
                            let remaining_fraction =
                                bucket["remaining_fraction"].as_f64().ok_or_else(|| {
                                    ProviderError::Failed(
                                        "agy usage json has a bucket without remaining_fraction"
                                            .to_string(),
                                    )
                                })?;
                            Ok(UsageBucket {
                                id: bucket["id"].as_str().unwrap_or_default().to_string(),
                                name: bucket["name"].as_str().unwrap_or_default().to_string(),
                                window: bucket["window"].as_str().unwrap_or_default().to_string(),
                                remaining_fraction,
                                reset_time: bucket["reset_time"]
                                    .as_str()
                                    .unwrap_or_default()
                                    .to_string(),
                            })
                        })
                        .collect::<Result<_, ProviderError>>()?,
                })
            })
            .collect()
    }

    pub(crate) fn pool(model: &str) -> &'static str {
        let low = model.to_ascii_lowercase();
        if low.contains("claude")
            || low.contains("gpt")
            || low.contains("opus")
            || low.contains("sonnet")
            || low.contains("haiku")
        {
            "agy-claude"
        } else {
            "agy-gemini"
        }
    }

    pub(crate) fn group_pool(group_name: &str) -> Option<&'static str> {
        let low = group_name.to_ascii_lowercase();
        if low.contains("claude") || low.contains("gpt") {
            Some("agy-claude")
        } else if low.contains("gemini") {
            Some("agy-gemini")
        } else {
            None
        }
    }

    pub(crate) fn pool_fallback_model(
        models: &Models,
        default: ModelDefault,
        pool: &str,
    ) -> Option<RunsOn> {
        let picked = if Self::pool(default.model) == pool {
            models
                .items()
                .iter()
                .find(|model| model.id == default.model)
        } else {
            None
        }
        .or_else(|| {
            models
                .items()
                .iter()
                .find(|model| Self::pool(&model.id) == pool)
        })?;
        let effort = if picked.efforts.iter().any(|effort| effort == default.effort) {
            default.effort.to_string()
        } else if picked.efforts.iter().any(|effort| effort == "high") {
            "high".to_string()
        } else {
            picked.efforts.last().cloned().unwrap_or_default()
        };
        let executor = models.kept_executor(&picked.id, "");
        Some(RunsOn {
            name: picked.id.clone(),
            effort,
            executor,
        })
    }
}
