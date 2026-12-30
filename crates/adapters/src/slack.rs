mod call;
pub mod oauth;
mod parse;

use std::sync::{Mutex, PoisonError};

use prw_core::slack::{Channel, Fail, Message, Person, PkceInfo, Slack, SlackTs, Who};
use prw_core::tokens::TokenPlace;
use prw_types::clock;
use prw_types::statedir::StateDir;

use self::call::{SlackCall, SlackHttp};
use self::oauth::{PkceState, SlackOAuth, SlackPkceLogin};
use self::parse::SlackParse;
use crate::keychain::Keychain;

const NO_TOKEN: &str = "no Slack token saved: paste one in Settings › Accounts";
const CHANNEL_TYPES: &str = "public_channel,private_channel,mpim,im";
const MAX_PAGES: usize = 100;

type TokenSource = Box<dyn Fn() -> Option<String> + Send + Sync>;

pub struct RestSlack {
    http: SlackHttp,
    token: TokenSource,
    state_dir: Option<StateDir>,
    pkce: Mutex<Option<SlackPkceLogin>>,
    workspace_url: Mutex<String>,
}

impl RestSlack {
    pub fn in_dir(state_dir: &StateDir) -> Self {
        let dir = state_dir.clone();
        let mut client = Self::with(oauth::DEFAULT_API_URL, move || {
            let kc = Keychain::in_dir(&dir);
            match SlackOAuth::refresh_if_due(oauth::DEFAULT_API_URL, &kc, clock::now()) {
                Ok(token) => token,
                Err(why) => {
                    tracing::warn!(%why, "could not refresh Slack token");
                    kc.get_slack().unwrap_or_else(|err| {
                        tracing::warn!(%err, "could not read Slack token");
                        None
                    })
                }
            }
        });
        client.state_dir = Some(state_dir.clone());
        client
    }

    pub fn with(url: &str, token: impl Fn() -> Option<String> + Send + Sync + 'static) -> Self {
        Self {
            http: SlackHttp::new(url),
            token: Box::new(token),
            state_dir: None,
            pkce: Mutex::new(None),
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

    fn token_place(&self) -> TokenPlace {
        match &self.state_dir {
            Some(dir) => Keychain::in_dir(dir).slack_place(),
            None => TokenPlace::None,
        }
    }

    fn save_token(&self, token: &str) -> Result<TokenPlace, Fail> {
        let Some(dir) = &self.state_dir else {
            return Err(Fail::Failed {
                code: String::new(),
                line: "no state folder configured for Slack token".into(),
            });
        };
        Keychain::in_dir(dir)
            .put_slack(token)
            .map_err(|why| Fail::Failed {
                code: String::new(),
                line: why.to_string(),
            })
    }

    fn start_pkce(&self, client_id: &str) -> Result<String, Fail> {
        let Some(dir) = &self.state_dir else {
            return Err(Fail::Failed {
                code: String::new(),
                line: "no state folder configured for Slack sign-in".into(),
            });
        };
        let login = SlackPkceLogin::start(client_id, dir)?;
        let url = login.authorize_url().to_string();
        let mut slot = self.pkce.lock().unwrap_or_else(PoisonError::into_inner);
        *slot = Some(login);
        Ok(url)
    }

    fn pkce_info(&self) -> PkceInfo {
        let mut slot = self.pkce.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(login) = slot.as_ref() else {
            return PkceInfo::default();
        };
        match login.poll() {
            PkceState::Waiting => PkceInfo {
                running: true,
                url: login.authorize_url().to_string(),
                error: String::new(),
            },
            PkceState::Done { .. } | PkceState::Cancelled => {
                *slot = None;
                PkceInfo::default()
            }
            PkceState::Failed(error) => {
                *slot = None;
                PkceInfo {
                    running: false,
                    url: String::new(),
                    error,
                }
            }
        }
    }

    fn cancel_pkce(&self) {
        let mut slot = self.pkce.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(login) = slot.take() {
            login.cancel();
        }
    }
}
