use serde_json::{json, Value};

use crate::mineentry::{list, text, truthy, unmarked};
use crate::mineitems::js_string;
use crate::mineowners::Groups;

const MOVES: [(&str, &str, &str); 5] = [
    (
        "start",
        "Start a new fix session",
        "PR Watch starts a session for this PR at its next check, in the PR's worktree with its staged work",
    ),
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

    fn telling(tell: &Value) -> bool {
        let state = text(&tell["state"]);
        state == "telling" || (state == "started" && truthy(&tell["session"]))
    }

    fn again(tell: &Value) -> bool {
        let state = text(&tell["state"]);
        state == "stopped" || ["telling", "started", "off"].contains(&state) && Groups::untold(tell)
    }

    fn moves(tell: &Value) -> Vec<(&'static str, &'static str, &'static str)> {
        let leftovers = !list(&tell["leftovers"]).is_empty();
        let wanted = |word: &str| match word {
            "keep" | "throw" => leftovers,
            "start" => text(&tell["state"]) == "ended" && !leftovers,
            "stop" => Self::telling(tell) && !Self::again(tell),
            _ => Self::again(tell),
        };
        let order = ["keep", "throw", "start", "stop", "again"];
        order
            .iter()
            .filter(|word| wanted(word))
            .filter_map(|word| MOVES.iter().find(|(one, ..)| one == word).copied())
            .collect()
    }

    pub(crate) fn json(&self) -> Value {
        let tell = self.tell();
        let moves = Self::moves(tell);
        if !truthy(&tell["state"]) || moves.is_empty() {
            return Value::Null;
        }
        let each: Vec<Value> = moves
            .iter()
            .map(|(word, words, tip)| json!({"do": word, "words": words, "tip": tip}))
            .collect();
        json!({
            "name": text(&tell["name"]), "session": text(&tell["session"]), "moves": each,
            "leftovers": list(&tell["leftovers"]),
        })
    }
}

#[cfg(test)]
#[path = "tests/minetell.rs"]
mod tests;
