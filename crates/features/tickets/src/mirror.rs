use prw_core::chat::Chat;
use prw_core::store::Connection;
use prw_core::story::Story;
use prw_core::table::Who;
use serde_json::{json, Value};

pub struct Mirror<'a> {
    pub key: &'a str,
    pub now: i64,
}

impl Mirror<'_> {
    pub fn show(&self, conn: &mut Connection, kind: &str, text: &str, who: &str, fields: Value) {
        let Self { key, now } = *self;
        let Ok(ticket) = key.parse::<prw_types::TicketKey>() else {
            return;
        };
        let story = Story::of(conn, &ticket).key;
        let Ok(chat) = Chat::open_record(conn, &json!({"key": story}), now) else {
            return;
        };
        let mut fields = fields;
        fields["key"] = json!(key);
        if kind == "plan" && fields["build"].is_null() {
            fields["build"] = json!(key);
        }
        let _ = Chat::add(conn, &chat.id, who, kind, text, &fields, now);
    }

    pub fn built(&self, conn: &mut Connection, who: Who) {
        let text = if who == Who::App {
            "PR Watch builds it by itself."
        } else {
            "Building it."
        };
        self.show(conn, "status", text, "app", json!({}));
    }
}
