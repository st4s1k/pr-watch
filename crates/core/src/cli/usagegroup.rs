use super::usagebucket::UsageBucket;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UsageGroup {
    pub name: String,
    pub description: String,
    pub buckets: Vec<UsageBucket>,
}
