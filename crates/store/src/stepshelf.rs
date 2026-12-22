use std::any::Any;
use std::collections::HashMap;

const MOST_DROPS: usize = 4;

#[derive(Default)]
pub(crate) struct StepShelf {
    drops: usize,
    slots: HashMap<String, Box<dyn Any + Send>>,
}

impl StepShelf {
    pub(crate) fn takes_rows(&self) -> bool {
        self.drops < MOST_DROPS
    }

    pub(crate) fn drop_rows(&mut self) {
        if !self.slots.is_empty() {
            self.drops += 1;
            self.slots.clear();
        }
    }

    pub(crate) fn end_step(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn has(&self, slot: &str) -> bool {
        self.slots.contains_key(slot)
    }

    pub(crate) fn put<M: Any + Send>(&mut self, slot: &str, rows: M) {
        self.slots.insert(slot.to_string(), Box::new(rows));
    }

    pub(crate) fn get<M: Any + Send>(&self, slot: &str) -> Option<&M> {
        self.slots.get(slot)?.downcast_ref::<M>()
    }
}

#[cfg(test)]
#[path = "tests/stepshelf.rs"]
mod tests;
