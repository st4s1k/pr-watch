use serde_json::Value;

use prw_types::conversationid::ConversationId;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HookPayload {
    pub detected: bool,
    pub session_id: Option<ConversationId>,
    pub conversation_id: Option<ConversationId>,
    pub transcript_path: Option<String>,
    pub tool_name: Option<String>,
    pub tool_input: Option<Value>,
    pub tool_call_id: Option<String>,
    pub last_assistant_message: Option<String>,
    pub stop_active: bool,
    pub stop_incomplete: bool,
    pub source: Option<String>,
    pub user_said: Option<String>,
}
