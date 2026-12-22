use crate::adfmark::AdfMark;
use crate::ticketparts::ShownPart;
use serde_json::Value;
use std::cell::OnceCell;

pub struct TicketDescription {
    doc: Value,
    pub has_table: bool,
    parts: OnceCell<Vec<ShownPart>>,
}

impl TicketDescription {
    pub fn of(doc: &Value) -> Self {
        Self {
            doc: doc.clone(),
            has_table: AdfMark::has_table(doc),
            parts: OnceCell::new(),
        }
    }

    pub fn is_of(&self, doc: &Value) -> bool {
        self.doc == *doc
    }

    pub fn parts(&self) -> &[ShownPart] {
        self.parts.get_or_init(|| ShownPart::all(&self.doc))
    }
}
