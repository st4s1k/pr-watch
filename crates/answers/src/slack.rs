use prw_types::tokenplace::TokenPlace;
use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SlackPkce {
    #[serde(deserialize_with = "NullDefault::read")]
    pub running: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub url: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub error: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SlackAccount {
    #[serde(deserialize_with = "NullDefault::read")]
    pub on: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub channels: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub interval: u64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub interval_choices: Vec<[String; 2]>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub client_id: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub token_saved: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub token_place: TokenPlace,
    #[serde(deserialize_with = "NullDefault::read")]
    pub signed_in: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub user: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub team: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub unread: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub pkce: SlackPkce,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SlackThread {
    #[serde(deserialize_with = "NullDefault::read")]
    pub channel: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub channel_name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ts: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub thread: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub user: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub replies: u32,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SlackMention {
    #[serde(deserialize_with = "NullDefault::read")]
    pub channel: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub channel_name: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub channel_kind: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub ts: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub user: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub link: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub mention: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub unread: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub at: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MentionsAnswer {
    #[serde(deserialize_with = "NullDefault::read")]
    pub enabled: bool,
    #[serde(deserialize_with = "NullDefault::read")]
    pub unread: usize,
    #[serde(deserialize_with = "NullDefault::read")]
    pub items: Vec<SlackMention>,
}
