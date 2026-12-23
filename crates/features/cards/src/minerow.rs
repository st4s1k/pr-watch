use std::cmp::Ordering;

use prw_answers::handsteps::{HandStep, HandSteps};
use prw_answers::mineparts::{GroupChoice, Offer, Person, Reviewers, TakenOff};
use prw_answers::myprs::{
    Card, CardAuto, CardColour, CardMark, CardStep, Fact, StoppedInfo, TicketClaim,
};
use prw_types::{clock, PrNumber};
use serde_json::Value;

use crate::mineentry::{list, text, truthy, Entry};
use crate::minefacts::Facts;
use crate::minefold::MineFold;
use crate::minego::MineGo;
use crate::minequeue::Queue;
use crate::minereview::MineReview;
use crate::minetell::MineTell;
use crate::pageheader::PageHeader;

const OWN_LINE: [&str; 2] = ["reviewing", "unreviewed"];

pub(crate) struct Row<'a> {
    pr: Entry<'a>,
}

impl<'a> Row<'a> {
    pub(crate) fn of(pr: &'a Value) -> Row<'a> {
        Row { pr: Entry(pr) }
    }

    pub(crate) fn key(&self) -> String {
        format!("{}#{}", text(&self.pr["repo"]), self.pr["number"])
    }

    fn state(&self) -> &'a Value {
        &self.pr.0["mineState"]
    }

    pub(crate) fn kind(&self) -> &'a str {
        text(&self.state()["kind"])
    }

    pub(crate) fn needs(&self) -> bool {
        truthy(&self.state()["needs"])
    }

    fn calls(&self) -> usize {
        let fix_live = text(&self.pr["state"]) == "fixing"
            && list(&self.pr["live"])
                .iter()
                .any(|line| truthy(&line["fix"]));
        if fix_live {
            return 0;
        }
        list(&self.pr["calls"]).len()
    }

    fn active(&self) -> i64 {
        let at = self.pr["activeAt"].as_str().and_then(clock::parse);
        at.unwrap_or(0)
    }

    pub(crate) fn order(&self, other: &Row) -> Ordering {
        let (mine, theirs) = (self.calls() > 0, other.calls() > 0);
        let newest = other.active().cmp(&self.active());
        let among_calls = if mine && theirs {
            newest
        } else {
            Ordering::Equal
        };
        let rank = |row: &Row| row.state()["rank"].as_i64().unwrap_or(0);
        theirs
            .cmp(&mine)
            .then(among_calls)
            .then(rank(self).cmp(&rank(other)))
            .then(newest)
    }

    fn mark(&self) -> CardMark {
        let state = self.state();
        let colour = text(&state["colour"]);
        match text(&state["mark"]) {
            "" if self.kind() == "reviewing" && colour != "red" => CardMark::Run,
            "" => match colour {
                "amber" => CardMark::You,
                "red" => CardMark::Fix,
                "blue" => CardMark::Run,
                _ => CardMark::Idle,
            },
            own => CardMark::of(own),
        }
    }

    fn own_line(&self) -> bool {
        let first = &self.pr["ready"]["line"]["items"][0];
        OWN_LINE.contains(&text(&first["kind"]))
    }

    fn fact(&self, header: &PageHeader, now: i64) -> Option<Fact> {
        let (state, ready) = (self.state(), &self.pr["ready"]);
        if self.kind() == "stopped" {
            let when = text(&state["when"]);
            return (!when.is_empty()).then(|| Fact {
                text: when.to_string(),
                ..Fact::default()
            });
        }
        let line = &state["line"];
        if truthy(line) {
            return Some(Fact {
                text: text(&line["text"]).to_string(),
                link: line["link"].as_str().map(str::to_string),
                link_name: line["linkName"].as_str().map(str::to_string),
                ..Fact::default()
            });
        }
        if truthy(ready) && !self.own_line() {
            let said = &ready["line"];
            let how = Some(text(&said["state"])).filter(|how| !how.is_empty());
            return Some(Fact {
                ready: Some(how.unwrap_or("ready").to_string()),
                left: said["left"].as_u64(),
                checks: truthy(&said["checks"]),
                say: text(&said["say"]).to_string(),
                ..Fact::default()
            });
        }
        let number = format!("#{}", self.pr["number"]);
        let when = text(&state["when"]);
        let after = when.strip_prefix(number.as_str()).unwrap_or(when);
        let said = after.strip_prefix(" · ").unwrap_or(after);
        let ticks = Queue::of(&self.pr, header, now).and_then(|queue| queue.ticks());
        (!said.is_empty()).then(|| Fact {
            text: said.to_string(),
            quiet: ticks.map(str::to_string),
            ..Fact::default()
        })
    }

    pub(crate) fn card(&self, header: &PageHeader, now: i64, with_extras: bool) -> Card {
        let (pr, state) = (&self.pr, self.state());
        let repo = text(&pr["repo"]);
        let number = PrNumber::new(pr["number"].as_u64().unwrap_or(0));
        let moved = Some(self.active()).filter(|at| *at != 0);
        let age = moved.map(|at| (now - at).max(0));
        let key = self.key();
        let stopped = (self.kind() == "stopped").then(|| {
            let stays = match text(&pr["stopped"]["left"]) {
                "conflicts_with_main" => {
                    "Its rebase stays where it stopped, with the files solved so far."
                }
                "reworking" => "Its branch, worktree and plan stay.",
                _ => "Its staged and unsaved files stay in your checkout.",
            };
            StoppedInfo {
                left: pr.left_word().to_string(),
                stays: stays.into(),
            }
        });
        let tell = MineTell::of(pr.0);
        Card {
            id: Some(format!("mine-{repo}-{}", pr["number"])),
            repo: repo.to_string(),
            number,
            title: text(&pr["title"]).to_string(),
            url: text(&pr["url"]).to_string(),
            lines: pr["lines"].as_u64(),
            draft: truthy(&pr["draft"]),
            stale: Some(truthy(&pr["stale"])),
            colour: CardColour::of(text(&state["colour"])),
            word: text(&state["word"]).to_string(),
            icon: state["icon"].as_str().map(str::to_string),
            tip: state["title"].as_str().map(str::to_string),
            mark: self.mark(),
            calls: self.calls(),
            age: age.map(clock::span),
            old: age.is_some_and(|age| age > clock::AGE_OLD),
            last_read: crate::github::last_read(&pr["lastRead"], now),
            fact: self.fact(header, now),
            steps: steps_of(&pr["mineSteps"]),
            fold: MineFold::of(pr.0, header, now),
            review: MineReview::of(pr.0, header, now),
            auto: CardAuto {
                auto_fix: truthy(&pr["autoFix"]["on"]),
                auto_push: truthy(&pr["fixPush"]["on"]),
            },
            auto_review: auto_review_of(pr.0),
            merge_after: merge_after_of(pr.0),
            ticket: pr["ticket"].as_str().map(str::to_string),
            plan: Vec::new(),
            go: with_extras.then(|| MineGo::of(pr.0, header, now)).flatten(),
            send_all: with_extras && tell.send_all(),
            tell: with_extras.then(|| tell.typed()).flatten(),
            wait_ticket: if with_extras {
                text(&pr["wait"]["ticket"]).to_string()
            } else {
                String::new()
            },
            ticket_stop: None,
            stopped,
            did: with_extras
                .then(|| Facts::of(pr.0, header, now).did(&key))
                .flatten(),
            hand: hand_of(&pr["hand"]),
            ticket_claim: ticket_claim_of(&pr["ticketClaim"]),
            reviewers: reviewers_of(&pr["reviewers"]),
            needs: Some(self.needs()),
            key,
        }
    }
}

fn auto_review_of(pr: &Value) -> Option<prw_answers::mineparts::AutoReviewLine> {
    let line = &pr["autoReview"];
    line.is_object()
        .then(|| prw_answers::mineparts::AutoReviewLine {
            on: truthy(&line["on"]),
            words: text(&line["words"]).to_string(),
        })
}

fn merge_after_of(pr: &Value) -> Option<prw_answers::mineparts::BlockedLine> {
    let line = &pr["mergeAfter"];
    line.is_object()
        .then(|| prw_answers::mineparts::BlockedLine {
            lead: text(&line["lead"]).to_string(),
            key: text(&line["key"]).to_string(),
            url: text(&line["url"]).to_string(),
            rest: text(&line["rest"]).to_string(),
            text: text(&line["text"]).to_string(),
            hover: text(&line["hover"]).to_string(),
        })
}

fn steps_of(value: &Value) -> Vec<CardStep> {
    list(value)
        .iter()
        .map(|step| CardStep {
            name: text(&step["name"]).to_string(),
            state: text(&step["state"]).to_string(),
            word: text(&step["word"]).to_string(),
            fact: text(&step["fact"]).to_string(),
            lead: text(&step["lead"]).to_string(),
            clock: text(&step["clock"]).to_string(),
            since: text(&step["since"]).to_string(),
            life: text(&step["life"]).to_string(),
            doing: text(&step["doing"]).to_string(),
            doing_since: text(&step["doingSince"]).to_string(),
            doing_clock: text(&step["doingClock"]).to_string(),
            said: text(&step["said"]).to_string(),
            session: text(&step["session"]).to_string(),
            session_name: text(&step["sessionName"]).to_string(),
            url: text(&step["url"]).to_string(),
            label: text(&step["label"]).to_string(),
        })
        .collect()
}

fn hand_of(value: &Value) -> Option<HandSteps> {
    value.is_object().then(|| HandSteps {
        word: text(&value["word"]).to_string(),
        done: truthy(&value["done"]),
        tickable: truthy(&value["tickable"]),
        steps: list(&value["steps"])
            .iter()
            .map(|step| HandStep {
                text: text(&step["text"]).to_string(),
                ticked: truthy(&step["ticked"]),
            })
            .collect(),
    })
}

fn ticket_claim_of(value: &Value) -> Option<TicketClaim> {
    value.is_object().then(|| TicketClaim {
        key: text(&value["key"]).to_string(),
        name: text(&value["name"]).to_string(),
        line: text(&value["line"]).to_string(),
        closed: text(&value["closed"]).to_string(),
        hover: text(&value["hover"]).to_string(),
    })
}

fn reviewers_of(value: &Value) -> Option<Reviewers> {
    value.is_object().then(|| Reviewers {
        people: list(&value["people"])
            .iter()
            .map(|person| Person {
                login: text(&person["login"]).to_string(),
                approved: truthy(&person["approved"]),
            })
            .collect(),
        asked_line: text(&value["askedLine"]).to_string(),
        off: list(&value["off"])
            .iter()
            .map(|off| TakenOff {
                login: text(&off["login"]).to_string(),
                at: text(&off["at"]).to_string(),
            })
            .collect(),
        default: value["default"].is_object().then(|| Offer {
            group: text(&value["default"]["group"]).to_string(),
            count: usize::try_from(value["default"]["count"].as_u64().unwrap_or(0)).unwrap_or(0),
            own: truthy(&value["default"]["own"]),
        }),
        groups: list(&value["groups"])
            .iter()
            .map(|group| GroupChoice {
                name: text(&group["name"]).to_string(),
                count: usize::try_from(group["count"].as_u64().unwrap_or(0)).unwrap_or(0),
                new: list(&group["new"])
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect(),
            })
            .collect(),
    })
}
