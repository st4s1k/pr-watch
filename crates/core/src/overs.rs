use std::collections::HashMap;

const EVERY: i64 = 3600;

#[derive(Default)]
pub struct Overs {
    last: HashMap<String, i64>,
}

impl Overs {
    pub fn due(&mut self, span: &str, now: i64) -> bool {
        let due = self.last.get(span).is_none_or(|last| now - last >= EVERY);
        if due {
            self.last.insert(span.to_string(), now);
        }
        due
    }
}

#[cfg(test)]
#[path = "tests/overs.rs"]
mod tests;
