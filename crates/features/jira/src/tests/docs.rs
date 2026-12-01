use prw_core::store::{self, Connection};
use serde_json::{json, Value};

pub(crate) fn words(said: &str) -> Value {
    json!([{"type": "text", "text": said}])
}

pub(crate) fn paragraph(said: &str) -> Value {
    json!({"type": "paragraph", "content": words(said)})
}

pub(crate) fn heading(said: &str) -> Value {
    json!({"type": "heading", "attrs": {"level": 4}, "content": words(said)})
}

pub(crate) fn doc(nodes: &[Value]) -> Value {
    json!({"type": "doc", "version": 1, "content": nodes})
}

pub(crate) fn comment(id: &str, nodes: &[Value]) -> Value {
    json!({"id": id, "body": doc(nodes)})
}

pub(crate) fn memory() -> Connection {
    store::open(std::path::Path::new(":memory:")).expect("a store")
}

pub(crate) fn kept(conn: &Connection) -> Vec<String> {
    prw_core::keep::Keep::on(conn)
        .notes(crate::OWN)
        .expect("the notes")
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}
