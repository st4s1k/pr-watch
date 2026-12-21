use std::any::Any;
use std::collections::HashMap;

#[derive(Default)]
pub(crate) struct StepShelf {
    steps: usize,
    slots: HashMap<String, Box<dyn Any + Send>>,
}

impl StepShelf {
    pub(crate) fn enter(&mut self) {
        self.steps += 1;
    }

    pub(crate) fn leave(&mut self) {
        self.steps = self.steps.saturating_sub(1);
        if self.steps == 0 {
            self.clear();
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.steps > 0
    }

    pub(crate) fn clear(&mut self) {
        self.slots.clear();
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
