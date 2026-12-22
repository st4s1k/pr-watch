use prw_jira::{RefusedGiven, Words};
use prw_types::TicketKey;

pub(crate) struct GivenWords {
    pub key: TicketKey,
    pub source: String,
    pub updated: String,
    pub words: Words,
    pub refusal: Option<RefusedGiven>,
}
