use crate::cardthread::{TellKind, TellState};
use prw_answers::myprs::{Tell, TellMove};

use crate::mineentry::unmarked;
use crate::owncard::OwnCard;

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
    pr: &'a OwnCard,
}

impl<'a> MineTell<'a> {
    pub(crate) fn of(pr: &'a OwnCard) -> Self {
        MineTell { pr }
    }

    fn tell(&self) -> Option<&'a TellState> {
        self.pr.thread.as_ref().and_then(|t| t.tell.as_ref())
    }

    pub(crate) fn send_all(&self) -> bool {
        let Some(review) = &self.pr.review else {
            return false;
        };
        let told = |id: &str| {
            self.pr
                .thread
                .as_ref()
                .and_then(|t| t.told.get(id))
                .is_some_and(|at| !at.is_empty())
        };
        review
            .findings
            .iter()
            .any(|finding| unmarked(finding) && !told(&finding.id))
    }

    pub(crate) fn telling(tell: &TellState) -> bool {
        tell.state == TellKind::Telling
            || (tell.state == TellKind::Started
                && tell.session.as_deref().is_some_and(|s| !s.is_empty()))
    }

    fn moves(tell: &TellState) -> Vec<(&'static str, &'static str, &'static str)> {
        let leftovers = !tell.leftovers.is_empty();
        let wanted = |word: &str| match word {
            "keep" | "throw" => leftovers,
            "stop" => Self::telling(tell),
            _ => tell.state == TellKind::Stopped,
        };
        let order = ["keep", "throw", "stop", "again"];
        order
            .iter()
            .filter(|word| wanted(word))
            .filter_map(|word| MOVES.iter().find(|(one, ..)| one == word).copied())
            .collect()
    }

    pub(crate) fn typed(&self) -> Option<Tell> {
        let tell = self.tell()?;
        let moves = Self::moves(tell);
        if moves.is_empty() {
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
        Some(Tell {
            name: tell.name.clone().unwrap_or_default(),
            session: tell.session.clone().unwrap_or_default(),
            moves: each,
            leftovers: tell.leftovers.clone(),
        })
    }
}

#[cfg(test)]
#[path = "tests/minetell.rs"]
mod tests;
