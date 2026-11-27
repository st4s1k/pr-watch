use serde_json::{json, Value};

use crate::mineentry::{list, said, short, span, text, truthy, Entry};
use crate::mineitems::{js_string, Item, MineItems};

const URGENT: [&str; 9] = [
    "stuck",
    "review stuck",
    "approval",
    "not mine",
    "waits",
    "idle",
    "on it",
    "sent",
    "holds",
];
const WORK: [&str; 3] = ["finding", "comment", "change"];
const TAKES: [&str; 3] = ["telling", "started", "no messaging"];
const SESSION: [&str; 7] = [
    "stuck", "approval", "not mine", "idle", "on it", "sent", "holds",
];

pub(crate) struct Group {
    pub key: String,
    pub who: String,
    pub tone: String,
    pub id: String,
    pub told: bool,
    pub live: String,
    pub facts: Vec<String>,
    pub items: Vec<Item>,
}

struct Context {
    repo: String,
    name: String,
    id: String,
    takes: bool,
    nobody: String,
    watch: bool,
    none: bool,
    live: String,
    live_id: String,
    solver: String,
    solver_id: String,
    checks: bool,
}

struct Kind {
    tone: &'static str,
    head: String,
    clock: String,
    since: Value,
}

pub(crate) struct Groups<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> Groups<'a> {
    pub(crate) fn of(pr: &'a Value, now: i64) -> Groups<'a> {
        Groups { pr: Entry(pr), now }
    }

    fn tell(&self) -> &'a Value {
        &self.pr.0["thread"]["tell"]
    }

    fn when(&self, stamp: &Value) -> String {
        said(stamp, self.now)
    }

    fn fix_line(&self) -> Option<&'a Value> {
        list(&self.pr.0["live"])
            .iter()
            .find(|line| truthy(&line["fix"]))
    }

    pub(crate) fn no_session(&self) -> bool {
        let tell = self.tell();
        let ended = ["ended", "none"].contains(&text(&tell["state"]));
        self.fix_line().is_none() && ended
    }

    pub(crate) fn yours(&self) -> bool {
        self.pr["state"] == "your_call" && !self.pr.open_comments().is_empty()
    }

    fn watch_moves(&self) -> bool {
        let missing = list(&self.pr["ready"]["missing"]);
        missing
            .iter()
            .find(|point| point["kind"] == "conflict")
            .is_some_and(|point| point["owner"] == "PR Watch")
    }

    pub(crate) fn untold(tell: &Value) -> bool {
        let status = text(&tell["told"]["status"]);
        truthy(&tell["told"])
            && ["failed", "not delivered", "not reached"]
                .iter()
                .any(|word| status.contains(word))
    }

    fn context(&self) -> Context {
        let (tell, repo) = (self.tell(), text(&self.pr["repo"]));
        let name = text(&tell["name"]);
        let takes =
            !name.is_empty() && (TAKES.contains(&text(&tell["state"])) || Self::untold(tell));
        let nobody = "No session".to_string();
        let fix = self.fix_line().map(|line| text(&line["who"])).unwrap_or("");
        let solver = text(&self.pr["solve"]["who"]);
        Context {
            repo: repo.to_string(),
            name: if name.is_empty() {
                String::new()
            } else {
                short(name, repo)
            },
            id: text(&tell["session"]).to_string(),
            takes,
            nobody,
            watch: self.watch_moves(),
            none: self.no_session() && !self.yours(),
            live: if fix.is_empty() {
                String::new()
            } else {
                short(fix, repo)
            },
            live_id: fix.to_string(),
            solver: if solver.is_empty() {
                String::new()
            } else {
                short(solver, repo)
            },
            solver_id: solver.to_string(),
            checks: self.pr["state"] == "check_failing",
        }
    }

    pub(crate) fn groups(&self) -> Vec<Group> {
        let c = self.context();
        let owners = &self.pr.0["thread"]["owners"];
        let mut found: Vec<Group> = Vec::new();
        for mut item in MineItems::of(self.pr.0)
            .open()
            .into_iter()
            .filter(|item| !item.soft)
        {
            let owner = owners[item.id.as_str()].clone();
            let group = self.group_of(&item, &owner, &c);
            let at = match found.iter().position(|held| held.key == group.key) {
                Some(at) => at,
                None => {
                    found.push(group);
                    found.len() - 1
                }
            };
            item.owner = owner;
            found[at].items.push(item);
        }
        let line = self.fix_line();
        for group in &mut found {
            let lead = self.lead(&group.items);
            group.live = match line {
                Some(line) if group.key == format!("s:{}", c.live) => self.live_words(line),
                _ => String::new(),
            };
            self.head(group, lead.as_ref());
            let head = lead.map(|kind| kind.clock).unwrap_or_default();
            for item in &mut group.items {
                item.clock = self.clocked(&item.owner, &head);
            }
        }
        let rank = |group: &Group| match group.tone.as_str() {
            "red" => 0,
            "amber" => 1,
            "blue" => 2,
            _ => 3,
        };
        found.sort_by_key(|group| (rank(group), usize::from(group.key != "you")));
        found
    }

    pub(crate) fn not_required(&self) -> Vec<Item> {
        let all = MineItems::of(self.pr.0).open();
        all.into_iter().filter(|item| item.soft).collect()
    }

    fn group_of(&self, item: &Item, owner: &Value, c: &Context) -> Group {
        let kind = text(&owner["kind"]);
        let has = truthy(owner);
        let works = WORK.iter().any(|work| *work == item.kind);
        let solves = item.kind == "conflict" && !c.solver.is_empty();
        let session = |who: &str, id: &str| Group {
            key: format!("s:{who}"),
            who: who.to_string(),
            tone: String::new(),
            id: id.to_string(),
            told: who == c.name,
            live: String::new(),
            facts: Vec::new(),
            items: Vec::new(),
        };
        let plain = |key: &str, who: &str, tone: &str| Group {
            key: key.to_string(),
            who: who.to_string(),
            tone: tone.to_string(),
            told: false,
            ..session("", "")
        };
        let nobody = |tone: &str| plain("nobody", &c.nobody, tone);
        if item.call || (item.kind == "change" && self.pr["state"] == "your_call") {
            plain("you", "You", "amber")
        } else if has && SESSION.contains(&kind) && truthy(&owner["who"]) {
            session(&short(text(&owner["who"]), &c.repo), text(&owner["who"]))
        } else if has && kind == "review stuck" {
            plain("review", "The review", "")
        } else if has && kind == "waits" {
            nobody("")
        } else if !has
            && !c.live.is_empty()
            && (works || solves || (item.kind == "check" && c.checks))
        {
            session(&c.live, &c.live_id)
        } else if !has && c.none && (works || solves) {
            nobody("amber")
        } else if !has && c.takes && works {
            session(&c.name, &c.id)
        } else if !has && solves {
            session(&c.solver, &c.solver_id)
        } else if !has && item.kind == "change" {
            nobody("amber")
        } else if !has && item.kind == "conflict" && c.watch {
            plain("prwatch", "PR Watch", "blue")
        } else {
            plain("you", "You", "amber")
        }
    }

    fn lead(&self, items: &[Item]) -> Option<Kind> {
        let lead = items.iter().map(|item| &item.owner);
        let known = |owner: &&Value| URGENT.contains(&text(&owner["kind"]));
        let urgent = |owner: &&Value| URGENT.iter().position(|kind| *kind == text(&owner["kind"]));
        let owner = lead.filter(known).min_by_key(urgent)?;
        self.kind(owner)
    }

    fn minutes(&self, since: &Value) -> i64 {
        let at = since.as_str().and_then(prw_core::clock::parse);
        ((self.now - at.unwrap_or(0)).max(0) as f64 / 60.0).round() as i64
    }

    fn kind(&self, owner: &Value) -> Option<Kind> {
        let since = &owner["since"];
        let (mut since_out, mut tone) = (Value::Null, "blue");
        let stuck = || format!("stuck {} min", self.minutes(since));
        let on_it = || format!("on it {}", span(text(since), self.now));
        let idle = || format!("idle {}", span(text(since), self.now));
        let told = || format!("told {}", self.when(&owner["at"]));
        let (head, clock) = match text(&owner["kind"]) {
            "stuck" => {
                tone = "red";
                (format!("told {} · no answer", self.when(since)), stuck())
            }
            "review stuck" => {
                tone = "red";
                (format!("asked {} · no answer", self.when(since)), stuck())
            }
            "approval" => {
                tone = "amber";
                (
                    "waits for your approval in its window".to_string(),
                    "waits for your approval".to_string(),
                )
            }
            "not mine" => {
                tone = "amber";
                (
                    format!("says not mine, {}", self.when(&owner["at"])),
                    "says not mine".to_string(),
                )
            }
            "waits" => {
                tone = "amber";
                ("waits for a session".to_string(), String::new())
            }
            "idle" => {
                tone = "amber";
                since_out = since.clone();
                (idle(), idle())
            }
            "on it" => {
                since_out = since.clone();
                (on_it(), on_it())
            }
            "sent" => (told(), told()),
            "holds" => {
                let from = match truthy(since) {
                    true => format!(", since {}", self.when(since)),
                    false => String::new(),
                };
                let clock = match truthy(&owner["told"]) {
                    true => {
                        let answer = if truthy(&owner["answered"]) {
                            ""
                        } else {
                            " · no answer"
                        };
                        format!("told {}{answer}", self.when(&owner["told"]))
                    }
                    false => String::new(),
                };
                (format!("held by {}{from}", text(&owner["who"])), clock)
            }
            _ => return None,
        };
        Some(Kind {
            tone,
            head,
            clock,
            since: since_out,
        })
    }

    fn clocked(&self, owner: &Value, head: &str) -> Value {
        match self.kind(owner) {
            Some(kind) if !kind.clock.is_empty() && kind.clock != head => {
                json!({"text": kind.clock, "tone": kind.tone, "since": kind.since})
            }
            _ => Value::Null,
        }
    }

    fn head(&self, group: &mut Group, lead: Option<&Kind>) {
        let tell = self.tell();
        let words = match (lead, group.told) {
            (Some(kind), _) => kind.head.clone(),
            (None, true) => self.told_words(tell),
            (None, false) => String::new(),
        };
        group.tone = match lead {
            Some(kind) => kind.tone.to_string(),
            None if !group.tone.is_empty() => group.tone.clone(),
            None if Self::untold(tell) => "amber".to_string(),
            None => "blue".to_string(),
        };
        let timed = words
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "told");
        let told = group.told.then(|| self.told_facts(tell, timed));
        let facts = std::iter::once(words).chain(told.into_iter().flatten());
        group.facts = facts.filter(|fact| !fact.is_empty()).collect();
    }

    fn told_words(&self, tell: &Value) -> String {
        if Self::untold(tell) {
            let retry = match truthy(&tell["told"]["retryAt"]) {
                true => format!(
                    "PR Watch sends again at {}",
                    self.when(&tell["told"]["retryAt"])
                ),
                false => String::new(),
            };
            let said = [status(tell), retry];
            return said
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
        }
        match (truthy(&tell["told"]), text(&tell["state"])) {
            (true, _) => format!("told {}", self.when(&tell["told"]["at"])),
            (false, "no messaging") => format!("at its next prompt on {}", text(&tell["branch"])),
            _ => "gets them next".to_string(),
        }
    }

    fn told_facts(&self, tell: &Value, timed: bool) -> Vec<String> {
        let mut facts = Vec::new();
        let states = ["telling", "not mine", "no messaging"];
        if states.contains(&text(&tell["state"])) && truthy(&tell["name"]) {
            facts.push(self.how(tell));
        }
        if !list(&tell["leftovers"]).is_empty() {
            facts.push("Unsaved changes left from an earlier session".to_string());
        }
        let held = tell["told"]["status"] == "held";
        if !timed && truthy(&tell["told"]) && !Self::untold(tell) && !held {
            facts.push(format!("told {}", self.when(&tell["told"]["at"])));
        }
        if tell["told"]["status"] == "not reached" {
            facts.push(text(&tell["told"]["notice"]).to_string());
        }
        facts.into_iter().filter(|fact| !fact.is_empty()).collect()
    }

    fn how(&self, tell: &Value) -> String {
        let at = self.when(&tell["claimed"]["at"]);
        match text(&tell["claimed"]["by"]) {
            "session" => format!("claimed #{} at {at}", js_string(&tell["number"])),
            "card" => format!("given #{} at {at}", js_string(&tell["number"])),
            _ => "picked by PR Watch".to_string(),
        }
    }

    fn live_words(&self, line: &Value) -> String {
        let busy = match truthy(&line["busy"]) {
            true => {
                let since = text(&line["nowSince"]);
                let clock = (!since.is_empty()).then(|| span(since, self.now));
                [text(&line["now"]).to_string(), clock.unwrap_or_default()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ")
            }
            false => "idle".to_string(),
        };
        let parts = [text(&line["doing"]).to_string(), busy];
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

pub(crate) fn status(tell: &Value) -> String {
    let told = &tell["told"];
    match text(&told["status"]) {
        "held" => format!("waiting for your approval in {}", text(&tell["name"])),
        "not delivered" => "not delivered".to_string(),
        "failed" => format!("not sent: {}", text(&told["notice"])),
        "not reached" => "it no longer runs".to_string(),
        _ => String::new(),
    }
}

pub(crate) fn hover(session: &Value) -> String {
    match text(&session["asked"]) {
        "" => String::new(),
        asked => format!("Last asked: \"{asked}\""),
    }
}
