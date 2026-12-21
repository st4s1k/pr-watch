use crate::columns::Columns;
use crate::path;
use crate::read;
use crate::standing::{reached, Standing};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teammates {
    None,
    Open,
    Ended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QaAnswer {
    Can,
    Cannot,
    Empty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainRun {
    Green,
    Waiting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Before,
    At,
    Past,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnSubtask {
    pub key: String,
    pub finished: bool,
    pub merged_at: Option<i64>,
    pub place: Place,
}

#[derive(Clone, Debug)]
pub struct OwnSubtaskRaw {
    pub key: String,
    pub finished: bool,
    pub merged_at: Option<i64>,
    pub at: Standing,
}

#[derive(Clone, Debug)]
pub struct StandInInput {
    pub finish_in_jira: bool,
    pub story_yours: bool,
    pub teammates: Teammates,
    pub own: Vec<OwnSubtaskRaw>,
    pub story_at: Standing,
    pub story_moved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context<'a> {
    pub finish_in_jira: bool,
    pub story_yours: bool,
    pub story_status: Option<&'a str>,
    pub merge_status: Option<&'a str>,
    pub teammates: Teammates,
    pub own: &'a [OwnSubtask],
    pub this: &'a str,
    pub this_place: Place,
    pub story_reached: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandIn {
    AsToday,
    StoryRow,
    WaitRun,
    Stay,
    NeedQa,
    NeedRun,
}

pub(crate) fn place_of(columns: Option<&Columns>, at: &Standing, story_status: &str) -> Place {
    if at.category == read::DONE {
        return Place::Done;
    }
    if path::plain(&at.status) == path::plain(story_status) {
        return Place::At;
    }
    if reached(columns, at, story_status) {
        return Place::Past;
    }
    Place::Before
}

pub(crate) fn key_order(key: &str) -> (&str, u64, &str) {
    match key.rsplit_once('-') {
        Some((prefix, num)) => match num.parse::<u64>() {
            Ok(n) => (prefix, n, key),
            Err(_) => (key, 0, key),
        },
        None => (key, 0, key),
    }
}

pub fn last_own(own: &[OwnSubtask]) -> Option<&str> {
    let standing = own
        .iter()
        .filter(|sub| sub.finished && matches!(sub.place, Place::At | Place::Past))
        .max_by(|a, b| {
            a.merged_at
                .cmp(&b.merged_at)
                .then_with(|| key_order(&a.key).cmp(&key_order(&b.key)))
        });
    if let Some(sub) = standing {
        return Some(sub.key.as_str());
    }
    own.iter()
        .filter(|sub| sub.finished)
        .max_by(|a, b| {
            a.merged_at
                .cmp(&b.merged_at)
                .then_with(|| key_order(&a.key).cmp(&key_order(&b.key)))
        })
        .map(|sub| sub.key.as_str())
}

impl Context<'_> {
    pub fn decide(&self, qa: Option<QaAnswer>, run: Option<MainRun>) -> StandIn {
        if !self.finish_in_jira
            || self.story_status.is_none()
            || self.merge_status.is_none()
            || !self.story_yours
            || self.teammates == Teammates::None
        {
            return StandIn::AsToday;
        }
        match self.teammates {
            Teammates::None => StandIn::AsToday,
            Teammates::Open => {
                if self.own.iter().any(|sub| !sub.finished) {
                    return StandIn::AsToday;
                }
                if last_own(self.own) != Some(self.this) {
                    return StandIn::AsToday;
                }
                if self.this_place == Place::Past {
                    return StandIn::Stay;
                }
                let Some(qa) = qa else {
                    return StandIn::NeedQa;
                };
                if qa != QaAnswer::Can {
                    return StandIn::AsToday;
                }
                if self.this_place != Place::Before {
                    return StandIn::StoryRow;
                }
                match run {
                    None => StandIn::NeedRun,
                    Some(MainRun::Waiting) => StandIn::WaitRun,
                    Some(MainRun::Green) => StandIn::StoryRow,
                }
            }
            Teammates::Ended => match self.this_place {
                Place::At => {
                    if self.story_reached {
                        StandIn::AsToday
                    } else {
                        StandIn::Stay
                    }
                }
                Place::Past => StandIn::Stay,
                Place::Before | Place::Done => StandIn::AsToday,
            },
        }
    }
}

#[cfg(test)]
#[path = "tests/standin.rs"]
mod tests;
