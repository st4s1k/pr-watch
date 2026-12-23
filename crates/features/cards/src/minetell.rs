use prw_answers::myprs::{Tell, TellMove};
use serde_json::Value;

use crate::mineentry::{list, text, truthy, unmarked};
use crate::mineitems::js_string;

const MOVES: [(&str, &str, &str); 4] = [
    (
        "stop",
        "Stop telling",
        "pr-watch tells this session nothing more about this PR, and says so to it",
    ),
    (
        "keep",
        "Keep in a fix session",
        "Unsaved changes left from an earlier session move onto the PR's head, are staged, and a fix session starts there",
    ),
    (
        "throw",
        "Set aside",
        "Leftover changes of an earlier session are set aside in a git stash of the PR's copy until the PR merges, and the fix starts on a clean copy at the PR's head",
    ),
    (
        "again",
        "Tell again",
        "pr-watch tells this session the open findings again, then each new message",
    ),
];

pub(crate) struct MineTell<'a> {
    pr: &'a Value,
}

impl<'a> MineTell<'a> {
    pub(crate) fn of(pr: &'a Value) -> Self {
        MineTell { pr }
    }

    fn tell(&self) -> &'a Value {
        &self.pr["thread"]["tell"]
    }

    pub(crate) fn send_all(&self) -> bool {
        let told = |finding: &Value| truthy(&self.pr["thread"]["told"][js_string(&finding["id"])]);
        list(&self.pr["review"]["findings"])
            .iter()
            .any(|finding| unmarked(finding) && !told(finding))
    }

    pub(crate) fn telling(tell: &Value) -> bool {
        let state = text(&tell["state"]);
        state == "telling" || (state == "started" && truthy(&tell["session"]))
    }

    fn moves(tell: &Value) -> Vec<(&'static str, &'static str, &'static str)> {
        let leftovers = !list(&tell["leftovers"]).is_empty();
        let wanted = |word: &str| match word {
            "keep" | "throw" => leftovers,
            "stop" => Self::telling(tell),
            _ => tell["state"] == "stopped",
        };
        let order = ["keep", "throw", "stop", "again"];
        order
            .iter()
            .filter(|word| wanted(word))
            .filter_map(|word| MOVES.iter().find(|(one, ..)| one == word).copied())
            .collect()
    }

    pub(crate) fn typed(&self) -> Option<Tell> {
        let tell = self.tell();
        let moves = Self::moves(tell);
        if !truthy(&tell["state"]) || moves.is_empty() {
            return None;
        }
        let each: Vec<TellMove> = moves
            .into_iter()
            .map(|(word, words, tip)| TellMove {
                word: word.into(),
                words: words.into(),
                tip: tip.into(),
            })
            .collect();
        let leftovers: Vec<String> = list(&tell["leftovers"])
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        Some(Tell {
            name: text(&tell["name"]).to_string(),
            session: text(&tell["session"]).to_string(),
            moves: each,
            leftovers,
        })
    }
}

#[cfg(test)]
#[path = "tests/minetell.rs"]
mod tests;
