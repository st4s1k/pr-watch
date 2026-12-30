use std::cmp::Ordering;
use std::fmt;

use crate::reach::Reach;
use crate::tokens::TokenPlace;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    NoToken(String),
    Refused(String),
    Scope(String),
    Limited { wait: u64, line: String },
    Network { reach: Reach, line: String },
    Failed { code: String, line: String },
}

impl fmt::Display for Fail {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::NoToken(line)
            | Fail::Refused(line)
            | Fail::Scope(line)
            | Fail::Limited { line, .. }
            | Fail::Network { line, .. }
            | Fail::Failed { line, .. } => out.write_str(line),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Who {
    pub user_id: String,
    pub user: String,
    pub team_id: String,
    pub team: String,
    pub url: String,
}

impl Who {
    pub fn permalink(&self, channel: &str, ts: &str, thread: &str) -> String {
        SlackTs::permalink(&self.url, channel, ts, thread)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Public,
    Private,
    Direct,
    Group,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Public => "public",
            Kind::Private => "private",
            Kind::Direct => "direct",
            Kind::Group => "group",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Channel {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub user: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub channel: String,
    pub ts: String,
    pub thread: String,
    pub user: String,
    pub text: String,
    pub replies: u32,
    pub link: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub shown: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlackTs {
    pub sec: u64,
    pub usec: u32,
}

impl SlackTs {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        let (sec_str, frac_str) = match trimmed.split_once('.') {
            Some((s, f)) => (s, f),
            None => (trimmed, ""),
        };
        if sec_str.is_empty() || !sec_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if !frac_str.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let Ok(sec) = sec_str.parse::<u64>() else {
            return None;
        };
        let mut padded = [b'0'; 6];
        for (slot, byte) in padded.iter_mut().zip(frac_str.bytes()) {
            *slot = byte;
        }
        let Ok(frac_text) = std::str::from_utf8(&padded) else {
            return None;
        };
        let Ok(usec) = frac_text.parse::<u32>() else {
            return None;
        };
        Some(Self { sec, usec })
    }

    pub fn compare(a: &str, b: &str) -> Ordering {
        match (Self::parse(a), Self::parse(b)) {
            (Some(left), Some(right)) => left.cmp(&right),
            (Some(_), None) => Ordering::Greater,
            (None, Some(_)) => Ordering::Less,
            (None, None) => a.cmp(b),
        }
    }

    pub fn is_after(candidate: &str, oldest: &str) -> bool {
        if oldest.is_empty() {
            return true;
        }
        Self::compare(candidate, oldest) == Ordering::Greater
    }

    pub fn format_secs(secs: i64) -> String {
        let whole = u64::try_from(secs.max(0)).unwrap_or(0);
        format!("{whole}.000000")
    }

    pub fn permalink(base: &str, channel: &str, ts: &str, thread: &str) -> String {
        let base = base.trim().trim_end_matches('/');
        let channel = channel.trim();
        let Some(parsed) = Self::parse(ts) else {
            return String::new();
        };
        if base.is_empty() || channel.is_empty() {
            return String::new();
        }
        let anchor = format!(
            "{base}/archives/{channel}/p{}{:06}",
            parsed.sec, parsed.usec
        );
        let thread = thread.trim();
        if !thread.is_empty() && thread != ts.trim() {
            format!("{anchor}?thread_ts={thread}&cid={channel}")
        } else {
            anchor
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PkceInfo {
    pub running: bool,
    pub url: String,
    pub error: String,
}

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Slack: Send + Sync {
    fn check(&self, token: &str) -> Result<Who, Fail>;
    fn who(&self) -> Result<Who, Fail>;
    fn channels(&self) -> Result<Vec<Channel>, Fail>;
    fn history(&self, channel: &str, oldest: &str) -> Result<Vec<Message>, Fail>;
    fn replies(&self, channel: &str, thread: &str, oldest: &str) -> Result<Vec<Message>, Fail>;
    fn search(&self, query: &str, oldest: &str) -> Result<Vec<Message>, Fail>;
    fn person(&self, user: &str) -> Result<Person, Fail>;
    fn token_place(&self) -> TokenPlace;
    fn save_token(&self, token: &str) -> Result<TokenPlace, Fail>;
    fn start_pkce(&self, client_id: &str) -> Result<String, Fail>;
    fn pkce_info(&self) -> PkceInfo;
    fn cancel_pkce(&self);
}
