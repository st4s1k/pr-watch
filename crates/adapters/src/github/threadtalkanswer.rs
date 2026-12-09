use prw_core::githost::ThreadTalk;
use prw_types::clock;
use serde_json::Value;

use super::fields::Fields;

pub(super) struct ThreadTalkAnswer;

impl ThreadTalkAnswer {
    pub(super) fn read(node: &Value) -> Option<ThreadTalk> {
        let node = Fields(node);
        (!node.0.is_null()).then(|| ThreadTalk {
            resolved: node.0["isResolved"] == true,
            said: node.get("comments").each("nodes", |one| {
                (
                    one.login_of("author").unwrap_or_default(),
                    one.0["createdAt"]
                        .as_str()
                        .and_then(clock::parse)
                        .unwrap_or(0),
                )
            }),
            bodies: node.get("comments").each("nodes", |one| one.text("body")),
        })
    }
}

#[cfg(test)]
#[path = "tests/threadtalkanswer.rs"]
mod tests;
