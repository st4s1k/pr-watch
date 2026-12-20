use prw_types::prkey::PrKey;
use serde::{Deserialize, Serialize};

use crate::wire::NullDefault;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BusyWay {
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BusyQuestion {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub queue: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub title: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub sub: String,
    pub pause: Option<BusyWay>,
    pub add: Option<BusyWay>,
    pub wait: Option<BusyWay>,
    pub kept: Option<String>,
}

impl BusyQuestion {
    pub fn ways(&self) -> Vec<(&'static str, &BusyWay)> {
        [
            ("pause", &self.pause),
            ("add", &self.add),
            ("wait", &self.wait),
        ]
        .into_iter()
        .filter_map(|(how, way)| way.as_ref().map(|way| (how, way)))
        .collect()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pressed {
    #[serde(deserialize_with = "NullDefault::read")]
    pub message: String,
    pub busy: Option<BusyQuestion>,
}

impl Pressed {
    pub fn parse(body: &str) -> Result<Pressed, serde_json::Error> {
        serde_json::from_str(body)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewRefusal {
    pub message: String,
    pub line: Option<String>,
}

impl ReviewRefusal {
    pub fn line_or_message(&self) -> &str {
        self.line
            .as_deref()
            .filter(|line| !line.is_empty())
            .unwrap_or(&self.message)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Follow {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub branch: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RebasePr {
    #[serde(deserialize_with = "NullDefault::read")]
    pub key: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub branch: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub base: String,
    #[serde(deserialize_with = "NullDefault::read")]
    pub behind: u64,
    #[serde(deserialize_with = "NullDefault::read")]
    pub approvals: Vec<String>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub follow: Vec<Follow>,
}

impl RebasePr {
    pub fn named(&self) -> String {
        self.key.replacen('#', " #", 1)
    }

    fn follows(&self) -> String {
        if self.follow.is_empty() {
            return String::new();
        }
        let names: Vec<String> = self
            .follow
            .iter()
            .map(|one| one.key.replacen('#', " #", 1))
            .collect();
        let verb = if names.len() == 1 {
            "follows"
        } else {
            "follow"
        };
        format!(" · {} {verb}", names.join(", "))
    }

    pub fn line(&self) -> String {
        let drops = if self.approvals.is_empty() {
            String::new()
        } else {
            format!(" · drops {}", self.approvals.join(", "))
        };
        format!(
            "{} · {} · behind {}{drops}{}",
            self.named(),
            self.branch,
            self.behind,
            self.follows()
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RebaseFacts {
    #[serde(deserialize_with = "NullDefault::read")]
    pub prs: Vec<RebasePr>,
    #[serde(deserialize_with = "NullDefault::read")]
    pub refused: Vec<String>,
}

impl RebaseFacts {
    pub fn parse(body: &str) -> Result<RebaseFacts, serde_json::Error> {
        serde_json::from_str(body)
    }

    pub fn refusal_of(&self, key: &str) -> String {
        let own = format!("{}: ", key.replacen('#', " #", 1));
        self.refused
            .iter()
            .find(|line| line.starts_with(&own))
            .or(self.refused.first())
            .cloned()
            .unwrap_or_else(|| "Nothing to rebase".into())
    }

    pub fn question(&self) -> Option<(String, String, &'static str)> {
        let first = self.prs.first()?;
        let (title, words) = match self.prs.len() {
            1 => (
                format!("Rebase {} on {}?", first.named(), first.base),
                "Rebase",
            ),
            count => (format!("Rebase {count} PRs on main?"), "Rebase all"),
        };
        let mut lines: Vec<String> = self.prs.iter().map(RebasePr::line).collect();
        lines.push("Your branch moves onto main. Nobody's commits are lost; CI runs again.".into());
        if !self.refused.is_empty() {
            lines.push(format!("Left alone: {}", self.refused.join("; ")));
        }
        Some((title, lines.join("\n"), words))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MinePress {
    Mark {
        id: String,
        mark: String,
    },
    Send {
        id: Option<String>,
    },
    Tell {
        how: String,
        session: String,
        name: String,
    },
    Rebase {
        keys: Vec<String>,
    },
    Rerun {
        check: String,
    },
    ChangeDone {
        id: String,
    },
    TeamMark {
        id: String,
        mark: String,
    },
    TeamPost {
        id: String,
    },
    WaitSet {
        ticket: String,
        who: String,
        what: String,
        link: String,
        story: bool,
    },
    WaitClear {
        ticket: String,
    },
    AfterClear,
    Reviewers {
        add: Vec<String>,
        remove: Vec<String>,
    },
    ConditionMet {
        n: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapTarget {
    Pr(PrKey),
    Ticket(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StagesTarget {
    Pr(PrKey),
    Review(PrKey),
    Ticket(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitSet {
    pub pr: PrKey,
    pub ticket: String,
    pub who: String,
    pub what: String,
    pub link: String,
    pub story: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchKind {
    AutoReview,
    Notify,
    AutoRebase,
    MineReview,
    AutoFix,
    AutoPush,
    AutoMerge,
    TicketPlan,
    TicketBuild,
    TicketFull,
}

impl SwitchKind {
    pub const ALL: [SwitchKind; 10] = [
        SwitchKind::AutoReview,
        SwitchKind::Notify,
        SwitchKind::AutoRebase,
        SwitchKind::MineReview,
        SwitchKind::AutoFix,
        SwitchKind::AutoPush,
        SwitchKind::AutoMerge,
        SwitchKind::TicketPlan,
        SwitchKind::TicketBuild,
        SwitchKind::TicketFull,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SwitchKind::AutoReview => "auto-review",
            SwitchKind::Notify => "notify",
            SwitchKind::AutoRebase => "auto-rebase",
            SwitchKind::MineReview => "mine-review",
            SwitchKind::AutoFix => "auto-fix",
            SwitchKind::AutoPush => "auto-push",
            SwitchKind::AutoMerge => "auto-merge",
            SwitchKind::TicketPlan => "ticket-plan",
            SwitchKind::TicketBuild => "ticket-build",
            SwitchKind::TicketFull => "ticket-full",
        }
    }

    pub fn parse_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.id() == id)
    }

    pub fn parse_word(word: &str) -> Option<(Self, bool, bool)> {
        let (rest, is_repo) = match word.strip_prefix("repo-") {
            Some(rest) => (rest, true),
            None => (word, false),
        };
        let (id, way) = rest.rsplit_once('-')?;
        let on = match way {
            "on" => true,
            "off" => false,
            _ => return None,
        };
        Some((Self::parse_id(id)?, on, is_repo))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchPress {
    pub kind: SwitchKind,
    pub on: bool,
    pub repo: Option<String>,
    pub from_panel: bool,
}

impl SwitchPress {
    pub fn audit_word(&self) -> String {
        let prefix = if self.repo.is_some() { "repo-" } else { "" };
        let way = if self.on { "on" } else { "off" };
        format!("{prefix}{}-{way}", self.kind.id())
    }
}
