use prw_jira::{Place, Section};
use serde_json::{json, Value};

use super::dev::Dev;
use super::known::Known;
use super::line::Line;
use super::markdown::Markdown;
use super::pullref::PullRef;
use super::storyfacts::StoryFacts;
use super::swap::Swap;
use super::wait::Wait;

const HEADING: &str = "Waiting on";

const REVIEW_WORDS: [&str; 27] = [
    "a", "an", "the", "review", "reviews", "and", "merge", "merged", "merges", "of", "on", "for",
    "pr", "one", "approval", "is", "in", "waits", "waiting", "needs", "its", "to", "be", "first",
    "before", "main's", "run",
];

enum Verdict {
    Stay(Vec<usize>),
    Go,
}

pub struct Waits<'a> {
    pub facts: &'a StoryFacts,
    pub before: Option<&'a StoryFacts>,
    pub known: &'a Known,
}

impl Waits<'_> {
    pub fn drawn(&self) -> Vec<Wait> {
        let facts = self.facts;
        let link = |label: &str, url: &str| Markdown::link(label, url);
        let mut found = Vec::new();
        for (at, pull) in facts.pulls.iter().enumerate() {
            if pull.mine && pull.open() {
                let text = format!("Review and merge of {}.", link(&pull.name(), &pull.url));
                found.push(Wait::new(text, Some(at), None, true));
            }
        }
        for (at, pull) in facts.pulls.iter().enumerate() {
            if pull.mine && pull.dev() == Dev::Waits {
                let text = format!("Main's run of {}.", link(&pull.name(), &pull.url));
                found.push(Wait::new(text, Some(at), None, false));
            }
        }
        for part in facts.parts.iter().filter(|part| part.mine && !part.over) {
            let reviewed = facts
                .pulls
                .iter()
                .any(|pull| pull.mine && pull.open() && pull.ticket == part.key);
            if reviewed {
                continue;
            }
            let part_link = link(&part.key, &part.url);
            let text = if part.by_hand {
                format!("A part by hand of {part_link}.")
            } else {
                format!("{part_link}: {}.", part.status)
            };
            found.push(Wait::new(text, None, Some(part.key.clone()), true));
        }
        for part in facts.parts.iter().filter(|part| !part.mine && !part.over) {
            let who = if part.assignee.is_empty() {
                "nobody"
            } else {
                part.assignee.as_str()
            };
            let text = format!("{}, {who}: {}.", link(&part.key, &part.url), part.status);
            found.push(Wait::new(text, None, Some(part.key.clone()), true));
        }
        found
    }

    fn review_only(line: &Line) -> bool {
        let words = line.words_left();
        !words.is_empty()
            && words
                .iter()
                .all(|word| REVIEW_WORDS.iter().any(|one| one == word))
    }

    fn pull_over(&self, line: &Line) -> bool {
        let refs = line.refs(self.facts);
        !refs.is_empty()
            && refs.iter().all(|one| match one {
                PullRef::Pull(at) => self.facts.pulls[*at].over(),
                PullRef::Other(_) => false,
            })
    }

    fn parts_done(&self, line: &Line) -> bool {
        let keys = line.keys();
        !keys.is_empty()
            && keys
                .iter()
                .all(|key| self.facts.part(key).is_some_and(|part| part.over))
            && keys
                .iter()
                .any(|key| self.facts.became_over(self.before, key))
    }

    fn drawn_form(&self, line: &Line) -> bool {
        let text = line.text().trim_end_matches('.');
        if let Some(key) = text.strip_prefix("A part by hand of ") {
            return self.facts.part(key).is_some();
        }
        let Some((head, status)) = text.rsplit_once(": ") else {
            return false;
        };
        let known = self
            .known
            .statuses
            .iter()
            .any(|one| one.eq_ignore_ascii_case(status));
        let (key, who) = head
            .split_once(", ")
            .map_or((head, None), |(key, who)| (key, Some(who)));
        let named = who.is_none_or(|who| {
            who == "nobody" || self.known.people.iter().any(|person| person == who)
        });
        known && named && self.facts.part(key).is_some()
    }

    fn judge(&self, line: &Line, drawn: &[Wait]) -> Verdict {
        if line.nothing() {
            return Verdict::Stay(Vec::new());
        }
        let squeezed: String = line.text().chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(at) = drawn.iter().position(|wait| wait.plain == squeezed) {
            return Verdict::Stay(vec![at]);
        }
        if self.pull_over(line) && Self::review_only(line) {
            return Verdict::Go;
        }
        if self.parts_done(line) || self.drawn_form(line) {
            return Verdict::Go;
        }
        let refs = line.refs(self.facts);
        let keys = line.keys();
        let covered = drawn
            .iter()
            .enumerate()
            .filter(|(_, wait)| {
                let pull = wait
                    .pull
                    .is_some_and(|at| refs.contains(&PullRef::Pull(at)));
                let part = wait.part.as_deref().is_some_and(|key| keys.contains(&key));
                wait.coverable && (pull || part)
            })
            .map(|(at, _)| at)
            .collect();
        Verdict::Stay(covered)
    }

    fn at(nodes: &mut [Value], place: Place) -> &mut Value {
        match place {
            (at, None) => &mut nodes[at],
            (at, Some(item)) => &mut nodes[at]["content"][item],
        }
    }

    fn mentioned(&self, line: &Line) -> Option<&super::part::Part> {
        let open: Vec<_> = line
            .keys()
            .iter()
            .filter_map(|key| self.facts.part(key))
            .filter(|part| !part.over)
            .collect();
        match open.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    pub fn draw(&self, nodes: &mut Vec<Value>) {
        let Some(mut bounds) = (Section { name: HEADING }).bounds(nodes) else {
            return;
        };
        if self.facts.lone() && self.facts.pulls.is_empty() {
            return;
        }
        let drawn = self.drawn();
        let places = Section::places(nodes, bounds.clone(), |_| true);
        let mut covered = vec![false; drawn.len()];
        let mut gone = Vec::new();
        let mut nothing = Vec::new();
        for place in &places {
            let first = Line::of(Self::at(nodes, *place));
            let line = match self.mentioned(&first) {
                Some(part) => {
                    let known = self.known;
                    Swap { known, part }.apply(Self::at(nodes, *place), first.text());
                    Line::of(Self::at(nodes, *place))
                }
                None => first,
            };
            match self.judge(&line, &drawn) {
                Verdict::Go => gone.push(*place),
                Verdict::Stay(has) => {
                    for at in has {
                        covered[at] = true;
                    }
                    if line.nothing() {
                        nothing.push(*place);
                    }
                }
            }
        }
        let added: Vec<&Wait> = drawn
            .iter()
            .zip(&covered)
            .filter(|(_, done)| !**done)
            .map(|(wait, _)| wait)
            .collect();
        if !added.is_empty() {
            gone.extend(nothing);
            gone.sort_unstable();
            for wait in added {
                Self::append(nodes, &mut bounds, &wait.text);
            }
        } else if gone.is_empty() && bounds.is_empty() && drawn.is_empty() {
            *nodes = Section::without(std::mem::take(nodes), &[], bounds);
            return;
        }
        if !gone.is_empty() {
            *nodes = Section::without(std::mem::take(nodes), &gone, bounds);
        }
    }

    fn append(nodes: &mut Vec<Value>, bounds: &mut std::ops::Range<usize>, text: &str) {
        let paragraph = Markdown::paragraph(text);
        let list = nodes[bounds.clone()]
            .iter()
            .rposition(|node| node["type"] == "bulletList" || node["type"] == "orderedList")
            .map(|at| bounds.start + at);
        if let Some(at) = list {
            let item = json!({"type": "listItem", "content": [paragraph]});
            if let Some(items) = nodes[at]["content"].as_array_mut() {
                items.push(item);
            }
        } else {
            nodes.insert(bounds.end, paragraph);
            bounds.end += 1;
        }
    }
}
