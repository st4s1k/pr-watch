use prw_types::TicketKey;

use crate::keptlines::KeptLines;
use crate::rules::storyfacts::StoryFacts;

pub(crate) struct Due {
    pub story: String,
    pub key: TicketKey,
    pub kept: Option<KeptLines>,
    pub updated: String,
    pub facts: StoryFacts,
    pub named: Vec<String>,
}
