mod call;
pub mod oauth;
mod parse;

use std::sync::{Mutex, PoisonError};

use prw_core::slack::{Channel, Fail, Message, Person, Slack, SlackTs, Who};
use prw_types::clock;
use prw_types::statedir::StateDir;

use self::call::{SlackCall, SlackHttp};
use self::oauth::SlackOAuth;
use self::parse::SlackParse;
use crate::keychain::Keychain;

const NO_TOKEN: &str = "no Slack token saved: paste one in Settings › Accounts";
const CHANNEL_TYPES: &str = "public_channel,private_channel,mpim,im";
const MAX_PAGES: usize = 100;

type TokenSource = Box<dyn Fn() -> Option<String> + Send + Sync>;

pub struct RestSlack {
    http: SlackHttp,
    token: TokenSource,
    workspace_url: Mutex<String>,
}

impl RestSlack {
    pub fn in_dir(state_dir: &StateDir) -> Self {
        let dir = state_dir.clone();
        Self::with(oauth::DEFAULT_API_URL, move || {
            let kc = Keychain::in_dir(&dir);
            match SlackOAuth::refresh_if_due(oauth::DEFAULT_API_URL, &kc, clock::now()) {
                Ok(token) => token,
                Err(_) => match kc.get_slack() {
                    Ok(token) => token,
                    Err(_) => None,
                },
            }
        })
    }

    pub fn with(url: &str, token: impl Fn() -> Option<String> + Send + Sync + 'static) -> Self {
        Self {
            http: SlackHttp::new(url),
            token: Box::new(token),
            workspace_url: Mutex::new(String::new()),
        }
    }

    fn saved_token(&self) -> Result<String, Fail> {
        (self.token)()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| Fail::NoToken(NO_TOKEN.into()))
    }

    fn paginate_cursor<T>(
        &self,
        kind: &'static str,
        base_params: &[(&str, &str)],
        mut parse: impl FnMut(&serde_json::Value) -> Vec<T>,
    ) -> Result<Vec<T>, Fail> {
        let token = self.saved_token()?;
        let mut all = Vec::new();
        let mut cursor: Option<String> = None;
        for page in 1..=MAX_PAGES {
            let mut params = base_params.to_vec();
            if let Some(ref cur) = cursor {
                params.push(("cursor", cur.as_str()));
            }
            let body = self
                .http
                .get(&SlackCall::of(kind).page(page), &token, &params)?;
            all.extend(parse(&body));
            cursor = SlackParse::next_cursor(&body);
            if cursor.is_none() {
                break;
            }
        }
        Ok(all)
    }

    fn read_messages(
        &self,
        kind: &'static str,
        channel: &str,
        thread: Option<&str>,
        oldest: &str,
    ) -> Result<Vec<Message>, Fail> {
        let mut params = vec![("channel", channel), ("limit", "200")];
        if let Some(ts) = thread {
            params.push(("ts", ts));
        }
        if !oldest.is_empty() {
            params.push(("oldest", oldest));
        }
        let base_url = self
            .workspace_url
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut all = self.paginate_cursor(kind, &params, |body| {
            SlackParse::history_messages(channel, body, &base_url)
                .into_iter()
                .filter(|msg| SlackTs::is_after(&msg.ts, oldest))
                .collect()
        })?;
        all.sort_by(|a, b| SlackTs::compare(&a.ts, &b.ts));
        Ok(all)
    }
}

impl Slack for RestSlack {
    fn check(&self, token: &str) -> Result<Who, Fail> {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            return Err(Fail::NoToken(NO_TOKEN.into()));
        }
        let body = self.http.post(&SlackCall::of("auth.test"), trimmed)?;
        Ok(SlackParse::who(&body))
    }

    fn who(&self) -> Result<Who, Fail> {
        let token = self.saved_token()?;
        let body = self.http.post(&SlackCall::of("auth.test"), &token)?;
        let who = SlackParse::who(&body);
        if !who.url.is_empty() {
            let mut slot = self
                .workspace_url
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            slot.clone_from(&who.url);
        }
        Ok(who)
    }

    fn channels(&self) -> Result<Vec<Channel>, Fail> {
        self.paginate_cursor(
            "conversations.list",
            &[
                ("types", CHANNEL_TYPES),
                ("exclude_archived", "true"),
                ("limit", "200"),
            ],
            SlackParse::channels,
        )
    }

    fn history(&self, channel: &str, oldest: &str) -> Result<Vec<Message>, Fail> {
        self.read_messages("conversations.history", channel, None, oldest)
    }

    fn replies(&self, channel: &str, thread: &str, oldest: &str) -> Result<Vec<Message>, Fail> {
        self.read_messages("conversations.replies", channel, Some(thread), oldest)
    }

    fn search(&self, query: &str, oldest: &str) -> Result<Vec<Message>, Fail> {
        let token = self.saved_token()?;
        let mut all = Vec::new();
        for page in 1..=MAX_PAGES {
            let page_text = page.to_string();
            let params = [
                ("query", query),
                ("sort", "timestamp"),
                ("sort_dir", "desc"),
                ("count", "100"),
                ("page", page_text.as_str()),
            ];
            let body = self.http.get(
                &SlackCall::of("search.messages").page(page),
                &token,
                &params,
            )?;
            let matches = SlackParse::search_matches(&body);
            let mut stopped = false;
            for msg in matches {
                if !SlackTs::is_after(&msg.ts, oldest) {
                    stopped = true;
                    break;
                }
                all.push(msg);
            }
            let pages = SlackParse::search_pages(&body);
            if stopped || page >= pages {
                break;
            }
        }
        all.sort_by(|a, b| SlackTs::compare(&a.ts, &b.ts));
        Ok(all)
    }

    fn person(&self, user: &str) -> Result<Person, Fail> {
        let token = self.saved_token()?;
        let body = self
            .http
            .get(&SlackCall::of("users.info"), &token, &[("user", user)])?;
        Ok(SlackParse::person(&body))
    }
}
