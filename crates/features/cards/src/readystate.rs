use serde_json::{json, Map, Value};

use crate::minefold::SESSION_CALL;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadyKind {
    Reviewing,
    Unreviewed,
    Findings,
    Local,
    Comments,
    Change,
    Readers,
    Draft,
    Go,
    Wait,
    AfterClosed,
    After,
    Base,
    Questions,
    Failing,
    Running,
    Conflict,
    Behind,
    Merge,
    Calls,
    SessionCall,
    Approval,
    TeammateReviewing,
    TeammateStopped,
    Gap,
    Fixed,
    Push,
    Finding,
}

const READY_KINDS: [(ReadyKind, &str); 28] = [
    (ReadyKind::Reviewing, "reviewing"),
    (ReadyKind::Unreviewed, "unreviewed"),
    (ReadyKind::Findings, "findings"),
    (ReadyKind::Local, "local"),
    (ReadyKind::Comments, "comments"),
    (ReadyKind::Change, "change"),
    (ReadyKind::Readers, "readers"),
    (ReadyKind::Draft, "draft"),
    (ReadyKind::Go, "go"),
    (ReadyKind::Wait, "wait"),
    (ReadyKind::AfterClosed, "afterClosed"),
    (ReadyKind::After, "after"),
    (ReadyKind::Base, "base"),
    (ReadyKind::Questions, "questions"),
    (ReadyKind::Failing, "failing"),
    (ReadyKind::Running, "running"),
    (ReadyKind::Conflict, "conflict"),
    (ReadyKind::Behind, "behind"),
    (ReadyKind::Merge, "merge"),
    (ReadyKind::Calls, "calls"),
    (ReadyKind::SessionCall, SESSION_CALL),
    (ReadyKind::Approval, "approval"),
    (ReadyKind::TeammateReviewing, "teammateReviewing"),
    (ReadyKind::TeammateStopped, "teammateStopped"),
    (ReadyKind::Gap, "gap"),
    (ReadyKind::Fixed, "fixed"),
    (ReadyKind::Push, "push"),
    (ReadyKind::Finding, "finding"),
];

impl ReadyKind {
    pub fn as_str(self) -> &'static str {
        READY_KINDS
            .iter()
            .find(|(kind, _)| *kind == self)
            .map_or("wait", |(_, name)| *name)
    }

    pub fn of(name: &str) -> Self {
        READY_KINDS
            .iter()
            .find(|(_, word)| *word == name)
            .map_or(ReadyKind::Wait, |(kind, _)| *kind)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadyOwner {
    You,
    PrWatch,
    TheReview,
    GitHub,
    Teammate,
    Named(String),
}

impl ReadyOwner {
    pub fn of(name: &str) -> Self {
        match name {
            "you" => ReadyOwner::You,
            "PR Watch" => ReadyOwner::PrWatch,
            "the review" => ReadyOwner::TheReview,
            "GitHub" => ReadyOwner::GitHub,
            "a teammate" => ReadyOwner::Teammate,
            other => ReadyOwner::Named(other.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            ReadyOwner::You => "you",
            ReadyOwner::PrWatch => "PR Watch",
            ReadyOwner::TheReview => "the review",
            ReadyOwner::GitHub => "GitHub",
            ReadyOwner::Teammate => "a teammate",
            ReadyOwner::Named(name) => name.as_str(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadyPress {
    pub word: &'static str,
    pub words: &'static str,
    pub tip: &'static str,
}

impl ReadyPress {
    pub fn json(&self) -> Value {
        json!({"do": self.word, "words": self.words, "tip": self.tip})
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadyAgain {
    #[default]
    None,
    Null,
    Press(ReadyPress),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadyLink {
    pub text: String,
    pub url: String,
}

impl ReadyLink {
    pub fn json(&self) -> Value {
        json!({"text": self.text, "url": self.url})
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadyPoint {
    pub point: u32,
    pub kind: ReadyKind,
    pub say: String,
    pub owner: ReadyOwner,
    pub act: Option<String>,
    pub n: Option<u32>,
    pub again: ReadyAgain,
    pub words: Option<String>,
    pub link: Option<ReadyLink>,
    pub asked: Option<Vec<String>>,
    pub since: Option<Option<String>>,
    pub ac: Option<String>,
    pub short: Option<String>,
}

impl Default for ReadyPoint {
    fn default() -> Self {
        Self {
            point: 0,
            kind: ReadyKind::Wait,
            say: String::new(),
            owner: ReadyOwner::You,
            act: None,
            n: None,
            again: ReadyAgain::None,
            words: None,
            link: None,
            asked: None,
            since: None,
            ac: None,
            short: None,
        }
    }
}

impl ReadyPoint {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("point".into(), json!(self.point));
        map.insert("kind".into(), json!(self.kind.as_str()));
        map.insert("say".into(), json!(self.say));
        map.insert("owner".into(), json!(self.owner.as_str()));
        if let Some(act) = &self.act {
            map.insert("act".into(), json!(act));
        }
        if let Some(n) = self.n {
            map.insert("n".into(), json!(n));
        }
        match &self.again {
            ReadyAgain::None => {}
            ReadyAgain::Null => {
                map.insert("again".into(), Value::Null);
            }
            ReadyAgain::Press(press) => {
                map.insert("again".into(), press.json());
            }
        }
        if let Some(words) = &self.words {
            map.insert("words".into(), json!(words));
        }
        if let Some(link) = &self.link {
            map.insert("link".into(), link.json());
        }
        if let Some(asked) = &self.asked {
            map.insert("asked".into(), json!(asked));
        }
        if let Some(since) = &self.since {
            map.insert("since".into(), json!(since));
        }
        if let Some(ac) = &self.ac {
            map.insert("ac".into(), json!(ac));
        }
        if let Some(short) = &self.short {
            map.insert("short".into(), json!(short));
        }
        Value::Object(map)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ReadyLineState {
    #[default]
    Ready,
    Review,
    Not,
}

impl ReadyLineState {
    pub const fn as_str(self) -> &'static str {
        match self {
            ReadyLineState::Ready => "ready",
            ReadyLineState::Review => "review",
            ReadyLineState::Not => "not",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadyLine {
    pub state: ReadyLineState,
    pub left: u64,
    pub checks: bool,
    pub items: Vec<ReadyPoint>,
    pub say: Option<String>,
    pub asked: Option<Vec<String>>,
}

impl ReadyLine {
    pub fn json(&self) -> Value {
        let mut map = Map::new();
        map.insert("state".into(), json!(self.state.as_str()));
        map.insert("left".into(), json!(self.left));
        map.insert("checks".into(), json!(self.checks));
        map.insert(
            "items".into(),
            Value::Array(self.items.iter().map(ReadyPoint::json).collect()),
        );
        if let Some(say) = &self.say {
            map.insert("say".into(), json!(say));
        }
        if let Some(asked) = &self.asked {
            map.insert("asked".into(), json!(asked));
        }
        Value::Object(map)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadyState {
    pub ready: bool,
    pub approval: bool,
    pub missing: Vec<ReadyPoint>,
    pub line: ReadyLine,
    pub heads_up: Vec<String>,
}

impl ReadyState {
    pub fn apply_solver(&mut self, who: &str) {
        let update = |points: &mut [ReadyPoint]| {
            for point in points {
                if point.kind != ReadyKind::Conflict {
                    continue;
                }
                let words = point
                    .say
                    .rsplit_once(" · ")
                    .map_or(point.say.as_str(), |(words, _)| words);
                point.say = format!("{words} · {who}");
                point.owner = ReadyOwner::of(who);
            }
        };
        update(&mut self.missing);
        update(&mut self.line.items);
    }

    pub fn json(&self) -> Value {
        json!({
            "ready": self.ready,
            "approval": self.approval,
            "missing": self.missing.iter().map(ReadyPoint::json).collect::<Vec<_>>(),
            "line": self.line.json(),
            "headsUp": self.heads_up,
        })
    }
}
