use prw_types::clock;
use serde_json::{json, Value};

const RUN: i64 = 5 * 60;
const NOT_A_BUBBLE: [&str; 6] = [
    "status",
    "changed",
    "switched",
    "edited",
    "working",
    "compacted",
];

pub struct Thread;

impl Thread {
    fn bubble(message: &Value) -> bool {
        !NOT_A_BUBBLE.contains(&message["kind"].as_str().unwrap_or(""))
    }

    fn at(message: &Value) -> Option<i64> {
        clock::parse(message["at"].as_str().unwrap_or(""))
    }

    fn joins(before: Option<&Value>, message: &Value) -> bool {
        let Some(before) = before else {
            return false;
        };
        let apart = Self::at(message)
            .zip(Self::at(before))
            .map(|(now, then)| now - then);
        Self::bubble(before)
            && Self::bubble(message)
            && before["who"] == message["who"]
            && apart.is_some_and(|apart| apart < RUN)
    }

    fn settled(chat: &Value, messages: &[Value], message: &Value) -> bool {
        let settles = chat["settles"].as_array().cloned().unwrap_or_default();
        let n = message["n"].as_i64().unwrap_or(0);
        messages.iter().any(|one| {
            one["n"].as_i64().unwrap_or(0) > n
                && (one["who"] == "you" || settles.contains(&one["kind"]))
        })
    }

    pub fn worded(chat: &Value, messages: &mut [Value]) {
        let elsewhere = chat["view"].as_str().is_some_and(|view| !view.is_empty());
        let words: Vec<(bool, bool, Value)> = (0..messages.len())
            .map(|at| {
                let message = &messages[at];
                let settled = Self::settled(chat, messages, message);
                let buttons = chat["buttons"][message["kind"].as_str().unwrap_or("")].clone();
                let shown = if settled || elsewhere || !buttons.is_array() {
                    json!([])
                } else {
                    buttons
                };
                let before = at.checked_sub(1).map(|before| &messages[before]);
                (Self::joins(before, message), settled, shown)
            })
            .collect();
        for (message, (run, settled, buttons)) in messages.iter_mut().zip(words) {
            message["run"] = json!(run);
            message["settled"] = json!(settled);
            message["buttons"] = buttons;
        }
    }

    pub fn working(messages: &[Value], now: &str) -> String {
        if let Some(own) = messages
            .last()
            .filter(|last| last["kind"] == "working")
            .and_then(|last| last["text"].as_str())
            .filter(|text| !text.is_empty())
        {
            return own.to_string();
        }
        let mut letters = now.chars();
        match letters.next() {
            Some(first) => first.to_uppercase().chain(letters).collect(),
            None => String::new(),
        }
    }
}

#[cfg(test)]
#[path = "tests/thread.rs"]
mod tests;
