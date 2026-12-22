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
    fn of(doc: &Value) -> Self {
        Self {
            doc: doc.clone(),
            has_table: AdfMark::has_table(doc),
            parts: OnceCell::new(),
        }
    }

    pub fn kept<'a>(slot: &'a mut Option<Self>, doc: &Value) -> &'a Self {
        if slot.as_ref().is_some_and(|kept| kept.doc != *doc) {
            *slot = None;
        }
        slot.get_or_insert_with(|| Self::of(doc))
    }

    pub fn parts(&self) -> &[ShownPart] {
        self.parts.get_or_init(|| ShownPart::all(&self.doc))
    }
}
