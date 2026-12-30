use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use prw_core::reach::Reach;
use prw_core::slack::Fail;
use prw_types::clock;
use prw_types::statedir::StateDir;
use reqwest::blocking::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::httpbody::{self, HttpBody};
use crate::httppool;
use crate::keychain::slack::SlackTokenRecord;
use crate::keychain::Keychain;

pub const DEFAULT_AUTH_URL: &str = "https://slack.com/oauth/v2/authorize";
pub const DEFAULT_API_URL: &str = "https://slack.com/api";
pub const USER_SCOPES: &str = "channels:read,groups:read,im:read,mpim:read,channels:history,groups:history,im:history,mpim:history,search:read,users:read";

const OAUTH_TIMEOUT: Duration = Duration::from_secs(20);
pub const CALLBACK_WAIT: Duration = Duration::from_secs(300);
const ACCEPT_POLL: Duration = Duration::from_millis(100);
const CALLBACK_OK_HTML: &str = "<!doctype html><html><body><p>Signed in to PR Watch. You may close this tab.</p></body></html>";
const CALLBACK_ERR_HTML: &str = "<!doctype html><html><body><p>Slack sign-in did not complete. Return to PR Watch.</p></body></html>";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PkceState {
    Waiting,
    Done { user_id: String, team: String },
    Failed(String),
    Cancelled,
}

pub struct SlackPkceLogin {
    authorize_url: String,
    redirect_uri: String,
    addr: String,
    state: Arc<Mutex<PkceState>>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl SlackPkceLogin {
    pub fn start(client_id: &str, state_dir: &StateDir) -> Result<Self, Fail> {
        Self::start_with(DEFAULT_AUTH_URL, DEFAULT_API_URL, client_id, state_dir)
    }

    pub fn start_with(
        auth_base: &str,
        api_base: &str,
        client_id: &str,
        state_dir: &StateDir,
    ) -> Result<Self, Fail> {
        Self::start_with_timeout(auth_base, api_base, client_id, state_dir, CALLBACK_WAIT)
    }

    pub fn start_with_timeout(
        auth_base: &str,
        api_base: &str,
        client_id: &str,
        state_dir: &StateDir,
        timeout: Duration,
    ) -> Result<Self, Fail> {
        let client_id = client_id.trim().to_string();
        if client_id.is_empty() {
            return Err(Fail::Failed {
                code: String::new(),
                line: "Write your Slack app Client ID first.".into(),
            });
        }
        let listener = TcpListener::bind("127.0.0.1:0").map_err(|why| Fail::Failed {
            code: String::new(),
            line: format!("could not open local callback listener: {why}"),
        })?;
        let local = listener.local_addr().map_err(|why| Fail::Failed {
            code: String::new(),
            line: format!("could not read callback address: {why}"),
        })?;
        if let Err(why) = listener.set_nonblocking(true) {
            return Err(Fail::Failed {
                code: String::new(),
                line: format!("could not configure callback listener: {why}"),
            });
        }
        let verifier = random_token(32)?;
        let challenge = pkce_challenge(&verifier);
        let oauth_state = random_token(16)?;
        let redirect_uri = format!("http://{local}/callback");
        let mut auth = reqwest::Url::parse(auth_base).map_err(|_| Fail::Failed {
            code: String::new(),
            line: "invalid Slack authorize URL".into(),
        })?;
        {
            let mut pairs = auth.query_pairs_mut();
            pairs.append_pair("client_id", &client_id);
            pairs.append_pair("user_scope", USER_SCOPES);
            pairs.append_pair("redirect_uri", &redirect_uri);
            pairs.append_pair("state", &oauth_state);
            pairs.append_pair("code_challenge", &challenge);
            pairs.append_pair("code_challenge_method", "S256");
        }
        let authorize_url = auth.to_string();
        let state = Arc::new(Mutex::new(PkceState::Waiting));
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = {
            let state = Arc::clone(&state);
            let cancel = Arc::clone(&cancel);
            let cfg = CallbackConfig {
                api_base: api_base.trim().trim_end_matches('/').to_string(),
                client_id,
                verifier,
                expected_state: oauth_state,
                redirect_uri: redirect_uri.clone(),
                state_dir: state_dir.clone(),
                timeout,
            };
            thread::spawn(move || {
                run_callback_server(&listener, &cfg, &state, &cancel);
            })
        };
        Ok(Self {
            authorize_url,
            redirect_uri,
            addr: local.to_string(),
            state,
            cancel,
            worker: Some(worker),
        })
    }

    pub fn authorize_url(&self) -> &str {
        &self.authorize_url
    }

    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    pub fn poll(&self) -> PkceState {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if matches!(*guard, PkceState::Waiting) {
            *guard = PkceState::Cancelled;
        }
        drop(guard);
        drop(TcpStream::connect(&self.addr));
    }
}

impl Drop for SlackPkceLogin {
    fn drop(&mut self) {
        self.cancel();
        if let Some(worker) = self.worker.take() {
            drop(worker.join());
        }
    }
}

pub struct SlackOAuth;

impl SlackOAuth {
    fn refresh_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(Mutex::default)
    }

    pub fn exchange_code(
        api_base: &str,
        client_id: &str,
        code: &str,
        code_verifier: &str,
        redirect_uri: &str,
        keychain: &Keychain,
        now: i64,
    ) -> Result<(SlackTokenRecord, String, String), Fail> {
        let params = [
            ("client_id", client_id),
            ("code", code),
            ("code_verifier", code_verifier),
            ("redirect_uri", redirect_uri),
        ];
        let body = post_oauth_form(api_base, &params)?;
        let record = record_from_oauth(&body, client_id, "", now)?;
        keychain
            .put_slack_record(&record)
            .map_err(|why| Fail::Failed {
                code: String::new(),
                line: format!("could not save Slack token: {why}"),
            })?;
        let user_id = body["authed_user"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let team = body["team"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        Ok((record, user_id, team))
    }

    pub fn refresh_if_due(
        api_base: &str,
        keychain: &Keychain,
        now: i64,
    ) -> Result<Option<String>, Fail> {
        let Some(kept) = keychain.get_slack_record().map_err(|why| Fail::Failed {
            code: String::new(),
            line: format!("could not read Slack token: {why}"),
        })?
        else {
            return Ok(None);
        };
        if !kept.record.needs_refresh(now) {
            return Ok(Some(kept.record.access_token));
        }
        let _guard = Self::refresh_lock()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(current) = keychain.get_slack_record().map_err(|why| Fail::Failed {
            code: String::new(),
            line: format!("could not read Slack token: {why}"),
        })?
        else {
            return Ok(None);
        };
        if !current.record.needs_refresh(now) {
            return Ok(Some(current.record.access_token));
        }
        let params = [
            ("grant_type", "refresh_token"),
            ("client_id", current.record.client_id.as_str()),
            ("refresh_token", current.record.refresh_token.as_str()),
        ];
        let body = post_oauth_form(api_base, &params)?;
        let updated = record_from_oauth(
            &body,
            &current.record.client_id,
            &current.record.refresh_token,
            now,
        )?;
        keychain
            .put_slack_record(&updated)
            .map_err(|why| Fail::Failed {
                code: String::new(),
                line: format!("could not save refreshed Slack token: {why}"),
            })?;
        Ok(Some(updated.access_token))
    }
}

struct CallbackConfig {
    api_base: String,
    client_id: String,
    verifier: String,
    expected_state: String,
    redirect_uri: String,
    state_dir: StateDir,
    timeout: Duration,
}

fn run_callback_server(
    listener: &TcpListener,
    cfg: &CallbackConfig,
    state: &Mutex<PkceState>,
    cancel: &AtomicBool,
) {
    let started = clock::begin();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        if started.elapsed() >= cfg.timeout {
            let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
            if matches!(*guard, PkceState::Waiting) {
                *guard = PkceState::Failed("Slack sign-in timed out".into());
            }
            return;
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                if cancel.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(result) = handle_callback(&mut stream, cfg) {
                    let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
                    *guard = result;
                    return;
                }
            }
            Err(why) if why.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(ACCEPT_POLL);
            }
            Err(why) => {
                let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
                *guard = PkceState::Failed(format!("callback listener failed: {why}"));
                return;
            }
        }
    }
}

fn handle_callback(stream: &mut TcpStream, cfg: &CallbackConfig) -> Option<PkceState> {
    if let Err(why) = stream.set_read_timeout(Some(Duration::from_secs(5))) {
        tracing::debug!(%why, "could not set callback read timeout");
    }
    let mut buf = [0u8; 4096];
    let read = match stream.read(&mut buf) {
        Ok(n) if n > 0 => n,
        Ok(_) => return None,
        Err(why) => {
            tracing::debug!(%why, "ignoring incomplete Slack callback connection");
            return None;
        }
    };
    let head = String::from_utf8_lossy(&buf[..read]);
    let target = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or_default();
    let Ok(parsed) = reqwest::Url::parse(&format!("http://127.0.0.1{target}")) else {
        write_html(stream, "400 Bad Request", CALLBACK_ERR_HTML);
        return None;
    };
    if parsed.path() != "/callback" {
        write_html(stream, "404 Not Found", "");
        return None;
    }
    let mut code = None;
    let mut got_state = None;
    let mut error = None;
    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => got_state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }
    if let Some(err) = error {
        write_html(stream, "200 OK", CALLBACK_ERR_HTML);
        return Some(PkceState::Failed(format!(
            "Slack sign-in was refused ({err})"
        )));
    }
    if got_state.as_deref() != Some(cfg.expected_state.as_str()) {
        write_html(stream, "400 Bad Request", CALLBACK_ERR_HTML);
        return Some(PkceState::Failed(
            "Slack sign-in state did not match".into(),
        ));
    }
    let Some(code) = code.filter(|c| !c.is_empty()) else {
        write_html(stream, "400 Bad Request", CALLBACK_ERR_HTML);
        return Some(PkceState::Failed(
            "Slack callback had no authorization code".into(),
        ));
    };
    let keychain = Keychain::in_dir(&cfg.state_dir);
    match SlackOAuth::exchange_code(
        &cfg.api_base,
        &cfg.client_id,
        &code,
        &cfg.verifier,
        &cfg.redirect_uri,
        &keychain,
        clock::now(),
    ) {
        Ok((_, user_id, team)) => {
            write_html(stream, "200 OK", CALLBACK_OK_HTML);
            Some(PkceState::Done { user_id, team })
        }
        Err(why) => {
            write_html(stream, "200 OK", CALLBACK_ERR_HTML);
            Some(PkceState::Failed(why.to_string()))
        }
    }
}

fn write_html(stream: &mut TcpStream, status: &str, body: &str) {
    let reply = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    drop(stream.write_all(reply.as_bytes()));
    drop(stream.flush());
}

fn post_oauth_form(api_base: &str, params: &[(&str, &str)]) -> Result<Value, Fail> {
    let trimmed = api_base.trim().trim_end_matches('/');
    let https_only = !HttpBody::is_loopback_http(trimmed);
    let client = Client::builder()
        .https_only(https_only)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(httppool::CONNECT_LIMIT)
        .timeout(OAUTH_TIMEOUT)
        .build()
        .map_err(|why| Fail::Failed {
            code: String::new(),
            line: format!("could not start Slack OAuth client: {why}"),
        })?;
    let mut form_url = reqwest::Url::parse("http://localhost/").map_err(|_| Fail::Failed {
        code: String::new(),
        line: "could not encode OAuth form".into(),
    })?;
    {
        let mut pairs = form_url.query_pairs_mut();
        for (k, v) in params {
            pairs.append_pair(k, v);
        }
    }
    let encoded = form_url.query().unwrap_or_default().to_string();
    let target = format!("{trimmed}/oauth.v2.access");
    let sent = client
        .post(&target)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Accept", "application/json")
        .body(encoded)
        .send()
        .map_err(|why| {
            let reach = if why.is_connect() {
                Reach::Offline
            } else {
                Reach::Lost
            };
            Fail::Network {
                reach,
                line: format!("no answer from Slack OAuth: {why}"),
            }
        })?;
    let status = sent.status().as_u16();
    let bytes = HttpBody::read_bytes(sent, httpbody::OAUTH_LIMIT).map_err(|why| Fail::Failed {
        code: String::new(),
        line: format!("could not read Slack OAuth response: {why}"),
    })?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| Fail::Failed {
        code: String::new(),
        line: format!("Slack OAuth returned unreadable HTTP {status}"),
    })?;
    if value["ok"].as_bool() != Some(true) {
        let code = value["error"].as_str().unwrap_or_default();
        return Err(Fail::Failed {
            code: code.to_string(),
            line: if code.is_empty() {
                format!("Slack OAuth failed (HTTP {status})")
            } else {
                format!("Slack OAuth failed ({code})")
            },
        });
    }
    Ok(value)
}

fn record_from_oauth(
    body: &Value,
    client_id: &str,
    fallback_refresh: &str,
    now: i64,
) -> Result<SlackTokenRecord, Fail> {
    let user = &body["authed_user"];
    let access = user["access_token"]
        .as_str()
        .or_else(|| body["access_token"].as_str())
        .unwrap_or_default()
        .trim();
    if access.is_empty() {
        return Err(Fail::Failed {
            code: String::new(),
            line: "Slack OAuth answer had no access token".into(),
        });
    }
    let refresh = user["refresh_token"]
        .as_str()
        .or_else(|| body["refresh_token"].as_str())
        .unwrap_or(fallback_refresh)
        .trim();
    let expires_in = user["expires_in"]
        .as_i64()
        .or_else(|| body["expires_in"].as_i64())
        .unwrap_or(0);
    let expires_at = if expires_in > 0 {
        now.saturating_add(expires_in)
    } else {
        0
    };
    Ok(SlackTokenRecord {
        access_token: access.to_string(),
        refresh_token: refresh.to_string(),
        expires_at,
        client_id: client_id.to_string(),
    })
}

fn random_token(bytes: usize) -> Result<String, Fail> {
    let mut buf = vec![0u8; bytes];
    getrandom4::fill(&mut buf).map_err(|why| Fail::Failed {
        code: String::new(),
        line: format!("could not generate OAuth nonce: {why}"),
    })?;
    Ok(URL_SAFE_NO_PAD.encode(&buf))
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}
