use crate::cardthread::{TellKind, TellState, TellToldStatus, ThreadOwner, ThreadOwnerKind};
use prw_answers::cardsessions::LiveSession;
use prw_pr::pr::Pr;
use prw_types::clock;

use crate::mineentry::{said_str, seconds_since_str, short, span, Entry};
use crate::mineitems::{Item, MineItems};
use crate::minetell::MineTell;
use crate::owncard::OwnCard;
use crate::ready::{ReadyKind, ReadyOwner};

const URGENT: [ThreadOwnerKind; 7] = [
    ThreadOwnerKind::Stuck,
    ThreadOwnerKind::Approval,
    ThreadOwnerKind::Waits,
    ThreadOwnerKind::Idle,
    ThreadOwnerKind::OnIt,
    ThreadOwnerKind::Sent,
    ThreadOwnerKind::Holds,
];
const WORK: [&str; 3] = ["finding", "comment", "change"];
const SESSION: [ThreadOwnerKind; 6] = [
    ThreadOwnerKind::Stuck,
    ThreadOwnerKind::Approval,
    ThreadOwnerKind::Idle,
    ThreadOwnerKind::OnIt,
    ThreadOwnerKind::Sent,
    ThreadOwnerKind::Holds,
];

pub(crate) struct Group {
    pub key: String,
    pub who: String,
    pub tone: String,
    pub told: bool,
    pub live: String,
    pub facts: Vec<String>,
    pub items: Vec<Item>,
}

struct Flags {
    stopped: bool,
    takes: bool,
    none: bool,
}

struct Context {
    repo: String,
    name: String,
    nobody: String,
    flags: Flags,
    live: String,
    solver: String,
    checks: bool,
    watch: bool,
}

struct Kind {
    tone: &'static str,
    head: String,
    clock: String,
}

pub(crate) struct Groups<'a> {
    pr: Entry<'a>,
    now: i64,
}

impl<'a> Groups<'a> {
    pub(crate) fn of(pr: &'a OwnCard, now: i64) -> Groups<'a> {
        Groups { pr: Entry(pr), now }
    }

    fn tell(&self) -> Option<&'a TellState> {
        self.pr.0.thread.as_ref().and_then(|t| t.tell.as_ref())
    }

    fn when(&self, stamp: Option<&str>) -> String {
        said_str(stamp, self.now)
    }

    fn fix_line(&self) -> Option<&'a LiveSession> {
        self.pr.0.sessions.live.iter().find(|line| line.fix)
    }

    pub(crate) fn no_session(&self) -> bool {
        self.fix_line().is_none() && self.tell().is_some_and(|t| t.state == TellKind::None)
    }

    pub(crate) fn yours(&self) -> bool {
        self.pr.state == Pr::YourCall && !self.pr.open_comments().is_empty()
    }

    fn watch_moves(&self) -> bool {
        self.pr.ready.as_ref().is_some_and(|ready| {
            ready
                .missing
                .iter()
                .find(|point| point.kind == ReadyKind::Conflict)
                .is_some_and(|point| point.owner == ReadyOwner::PrWatch)
        })
    }

    fn context(&self) -> Context {
        let tell = self.tell();
        let repo = self.pr.repo.as_str();
        let name = tell.and_then(|t| t.name.as_deref()).unwrap_or("");
        let nobody = "No session".to_string();
        let fix = self.fix_line().map_or("", |line| line.who.as_str());
        let solver = self
            .pr
            .sessions
            .solve
            .as_ref()
            .map_or("", |s| s.who.as_str());
        Context {
            repo: repo.to_string(),
            name: if name.is_empty() {
                String::new()
            } else {
                short(name, repo)
            },
            nobody,
            flags: Flags {
                stopped: tell.is_some_and(|t| t.stopped) && fix == name,
                takes: !name.is_empty() && tell.is_some_and(MineTell::telling),
                none: self.no_session() && !self.yours(),
            },
            live: if fix.is_empty() {
                String::new()
            } else {
                short(fix, repo)
            },
            solver: if solver.is_empty() {
                String::new()
            } else {
                short(solver, repo)
            },
            checks: self.pr.state == Pr::CheckFailing,
            watch: self.watch_moves(),
        }
    }

    pub(crate) fn groups(&self) -> Vec<Group> {
        let c = self.context();
        let owners = self.pr.thread.as_ref().map(|t| &t.owners);
        let mut found: Vec<Group> = Vec::new();
        for mut item in MineItems::of(self.pr.0)
            .open()
            .into_iter()
            .filter(|item| !item.soft)
        {
            let owner = owners.and_then(|map| map.get(&item.id)).cloned();
            let group = self.group_of(&item, owner.as_ref(), &c);
            let at = if let Some(at) = found.iter().position(|held| held.key == group.key) {
                at
            } else {
                found.push(group);
                found.len() - 1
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
                item.clock = self.clocked(item.owner.as_ref(), &head);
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

    fn group_of(&self, item: &Item, owner: Option<&ThreadOwner>, c: &Context) -> Group {
        let has = owner.is_some();
        let works = WORK.iter().any(|work| *work == item.kind);
        let solves = item.kind == "conflict" && !c.solver.is_empty();
        let session = |who: &str| Group {
            key: format!("s:{who}"),
            who: who.to_string(),
            tone: String::new(),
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
            ..session("")
        };
        let nobody = |tone: &str| plain("nobody", &c.nobody, tone);
        if item.call || (item.kind == "change" && self.pr.state == Pr::YourCall) {
            plain("you", "You", "amber")
        } else if let Some(owner) = owner.filter(|o| SESSION.contains(&o.kind) && !o.who.is_empty())
        {
            session(&short(&owner.who, &c.repo))
        } else if owner.is_some_and(|o| o.kind == ThreadOwnerKind::Waits) {
            nobody("")
        } else if !has && item.kind == "change" && c.flags.stopped {
            nobody("amber")
        } else if !has
            && !c.live.is_empty()
            && (works || solves || (item.kind == "check" && c.checks))
        {
            session(&c.live)
        } else if !has && c.flags.none && (works || solves) {
            nobody("amber")
        } else if !has && c.flags.takes && works {
            session(&c.name)
        } else if !has && solves {
            session(&c.solver)
        } else if !has && item.kind == "change" {
            nobody("amber")
        } else if !has && item.kind == "conflict" && c.watch {
            plain("prwatch", "PR Watch", "blue")
        } else {
            plain("you", "You", "amber")
        }
    }

    fn lead(&self, items: &[Item]) -> Option<Kind> {
        let urgent = |owner: &&ThreadOwner| URGENT.iter().position(|kind| *kind == owner.kind);
        let owner = items
            .iter()
            .filter_map(|item| item.owner.as_ref())
            .min_by_key(urgent)?;
        Some(self.kind(owner))
    }

    fn kind(&self, owner: &ThreadOwner) -> Kind {
        let since = owner.since.as_deref();
        let mut tone = "blue";
        let on_it = || format!("on it {}", span(since.unwrap_or(""), self.now));
        let idle = || format!("idle {}", span(since.unwrap_or(""), self.now));
        let told = || format!("told {}", self.when(owner.at.as_deref()));
        let (head, clock) = match owner.kind {
            ThreadOwnerKind::Stuck => {
                tone = "red";
                let head = match self.when(since).as_str() {
                    "" => "no answer".to_string(),
                    when => format!("told {when} · no answer"),
                };
                let clock = seconds_since_str(since, self.now).map_or_else(String::new, |secs| {
                    format!("stuck {}", clock::minute_span(secs))
                });
                (head, clock)
            }
            ThreadOwnerKind::Approval => {
                tone = "amber";
                (
                    "waits for your approval in its window".to_string(),
                    "waits for your approval".to_string(),
                )
            }
            ThreadOwnerKind::Waits => {
                tone = "amber";
                ("waits for a session".to_string(), String::new())
            }
            ThreadOwnerKind::Idle => {
                tone = "amber";
                (idle(), idle())
            }
            ThreadOwnerKind::OnIt => (on_it(), on_it()),
            ThreadOwnerKind::Sent => (told(), told()),
            ThreadOwnerKind::Holds => {
                let from = match since.filter(|s| !s.is_empty()) {
                    Some(s) => format!(", since {}", self.when(Some(s))),
                    None => String::new(),
                };
                let clock = match owner.told.as_deref().filter(|s| !s.is_empty()) {
                    Some(at) => {
                        let answer = if owner.answered { "" } else { " · no answer" };
                        format!("told {}{answer}", self.when(Some(at)))
                    }
                    None => String::new(),
                };
                (format!("held by {}{from}", owner.who), clock)
            }
        };
        Kind { tone, head, clock }
    }

    fn clocked(&self, owner: Option<&ThreadOwner>, head: &str) -> String {
        owner
            .map(|o| self.kind(o).clock)
            .filter(|clock| clock != head)
            .unwrap_or_default()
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
            None => "blue".to_string(),
        };
        let timed = words
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == "told");
        let told = group.told.then(|| self.told_facts(tell, timed));
        let facts = std::iter::once(words).chain(told.into_iter().flatten());
        group.facts = facts.filter(|fact| !fact.is_empty()).collect();
    }

    fn told_words(&self, tell: Option<&TellState>) -> String {
        match tell.and_then(|t| t.told.as_ref()) {
            Some(told) => format!("told {}", self.when(Some(told.at.as_str()))),
            None => "gets them next".to_string(),
        }
    }

    fn told_facts(&self, tell: Option<&TellState>, timed: bool) -> Vec<String> {
        let Some(tell) = tell else {
            return Vec::new();
        };
        let mut facts = Vec::new();
        if !tell.leftovers.is_empty() {
            facts.push("Unsaved changes left from an earlier session".to_string());
        }
        if let Some(told) = tell
            .told
            .as_ref()
            .filter(|t| !timed && t.status != TellToldStatus::Held)
        {
            facts.push(format!("told {}", self.when(Some(told.at.as_str()))));
        }
        facts
    }

    fn live_words(&self, line: &LiveSession) -> String {
        let busy = if line.busy {
            let since = line.now_since.as_deref().unwrap_or("");
            let clock = (!since.is_empty()).then(|| span(since, self.now));
            [line.now.clone(), clock.unwrap_or_default()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
        } else {
            "idle".to_string()
        };
        let parts = [line.doing.clone(), busy];
        parts
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}
