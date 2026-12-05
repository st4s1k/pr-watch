use super::usagebucket::UsageBucket;

#[derive(Clone, Debug, PartialEq)]
pub struct UsageGroup {
    pub name: String,
    pub description: String,
    pub buckets: Vec<UsageBucket>,
}
