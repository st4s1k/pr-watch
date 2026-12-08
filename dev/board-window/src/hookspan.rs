use crate::devchat::DevChat;
use serde_json::Value;
use tracing::field::Empty;
use tracing::Span;

pub struct HookSpan(Span);

impl HookSpan {
    pub fn open(hook: &str, payload: Option<&Value>) -> HookSpan {
        let span = tracing::info_span!(
            "hook",
            hook,
            tool = Empty,
            sid = Empty,
            verdict = Empty,
            rule = Empty
        );
        if let Some(payload) = payload {
            if let Some((tool, _)) = DevChat::tool_and_input(payload) {
                span.record("tool", tool.as_str());
            }
            if let Some(sid) = DevChat::session_id(payload) {
                span.record("sid", sid.as_str());
            }
        }
        HookSpan(span)
    }

    pub fn verdict(&self, verdict: &str) {
        self.0.record("verdict", verdict);
    }

    pub fn rule(&self, rule: &str) {
        self.0.record("rule", rule);
    }
}
