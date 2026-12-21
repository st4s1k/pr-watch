use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_store::story::Story;
use serde_json::{json, Value};

pub struct Mirror<'a> {
    pub key: &'a str,
    pub now: i64,
}

impl Mirror<'_> {
    pub fn show(&self, conn: &mut Db, kind: &str, text: &str, who: &str, fields: Value) {
        let Self { key, now } = *self;
        let Some(args) = self.args(conn) else {
            return;
        };
        let Ok(chat) = Chat::open_record(conn, &args, now) else {
            return;
        };
        let mut fields = fields;
        fields["key"] = json!(key);
        if kind == "plan" && fields["build"].is_null() {
            fields["build"] = json!(key);
        }
        Chat::add(conn, &chat.id, who, kind, text, &fields, now).or_log("mirror chat message");
    }

    fn args(&self, conn: &Db) -> Option<Value> {
        let ticket = self.key.parse::<prw_types::TicketKey>().ok()?;
        Some(json!({"key": Story::of(conn, &ticket).key}))
    }

    pub fn round(&self, conn: &mut Db, card: &Value) {
        let Some(chat) = self
            .args(conn)
            .and_then(|args| Chat::find_open(conn, &args).ok().flatten())
        else {
            return;
        };
        let asked = Chat::messages(conn, &chat.id, 0)
            .into_iter()
            .rfind(|message| message["kind"] == "ask" && message["fields"]["key"] == self.key)
            .and_then(|message| message["n"].as_i64());
        if let Some(n) = asked {
            Chat::mark(conn, &chat.id, n, "round", card.clone());
        }
    }

    pub fn built(&self, conn: &mut Db, who: Who) {
        let text = if who == Who::App {
            "PR Watch builds it by itself."
        } else {
            "Building it."
        };
        self.show(conn, "status", text, "app", json!({}));
    }
}
