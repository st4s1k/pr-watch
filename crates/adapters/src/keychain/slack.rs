use std::fmt;

use prw_core::process::Failed;
use prw_core::tokens::TokenPlace;
use serde::{Deserialize, Serialize};

pub(crate) const SERVICE_SLACK: &str = "pr-watch-slack";
pub(crate) const ACCOUNT_SLACK: &str = "slack";
const REFRESH_LEAD_SECS: i64 = 300;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlackTokenRecord {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_at: i64,
    #[serde(default)]
    pub client_id: String,
}

impl SlackTokenRecord {
    pub fn plain(token: &str) -> Self {
        Self {
            access_token: token.trim().to_string(),
            refresh_token: String::new(),
            expires_at: 0,
            client_id: String::new(),
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.starts_with('{') {
            let Ok(record) = serde_json::from_str::<Self>(trimmed) else {
                return None;
            };
            return (!record.access_token.trim().is_empty()).then_some(record);
        }
        Some(Self::plain(trimmed))
    }

    pub fn encode(&self) -> Result<String, Failed> {
        serde_json::to_string(self)
            .map_err(|why| Failed::Said(format!("cannot encode Slack token record: {why}")))
    }

    pub fn needs_refresh(&self, now: i64) -> bool {
        !self.refresh_token.trim().is_empty()
            && self.expires_at > 0
            && now.saturating_add(REFRESH_LEAD_SECS) >= self.expires_at
    }
}

impl fmt::Debug for SlackTokenRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlackTokenRecord")
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .field("client_id", &self.client_id)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSlack {
    pub record: SlackTokenRecord,
    pub place: TokenPlace,
}
