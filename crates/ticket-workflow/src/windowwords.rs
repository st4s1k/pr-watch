use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::Receiver;

use prw_action::action::{ButtonWord, LoopButton, Word};
use prw_core::here::Here;
use prw_sessions::page::Page;
#[cfg(target_os = "macos")]
use prw_types::failure::refused;
use prw_types::failure::{usage, Failure, Reply};
use prw_types::statedir::StateDir;
use prw_types::window;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::appstart::AppStart;
use prw_window::banner::Banner;
use prw_window::claimask::ClaimQuestion;
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal};
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::Health;
use prw_window::history::HistoryAnswer;
use prw_window::icon::AppIcon;
use prw_window::logs::{LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPr, MergedPress};
use prw_window::myprs::MyPrs;
#[cfg(target_os = "macos")]
use prw_window::notifier::{Notifier, Posted};
use prw_window::panel::{PanelAnswer, PanelPress};
use prw_window::prw::{CardAction, Prw, TicketPress, Told};
use prw_window::query::Query;
use prw_window::queue::QueueAnswer;
use prw_window::rebaseask::RebaseFacts;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::refusal::Refusal;
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::stages::{StagesAnswer, REVIEW, TICKET};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::UpdateLine;
use prw_window::usage::UsageAnswer;
use prw_window::wake::Wake;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use prw_window::window::Window;
use serde_json::json;

use crate::app::App;
use crate::appshell::AppAround;

pub struct WindowWords<'a> {
    pub(crate) app: &'a App,
}

impl WindowWords<'_> {
    pub fn as_the_app(program: Option<&std::ffi::OsStr>, raw: Vec<String>) -> Vec<String> {
        let own = program
            .and_then(|program| Path::new(program).file_name())
            .is_some_and(|name| {
                #[cfg(feature = "dev")]
                {
                    name == "PR Watch" || name == "PR Watch (Dev)"
                }
                #[cfg(not(feature = "dev"))]
                {
                    name == "PR Watch"
                }
            });
        if !own || raw.first().and_then(|first| Word::parse(first)).is_some() {
            return raw;
        }
        ["window".to_string(), "--app".to_string()]
            .into_iter()
            .chain(raw.into_iter().filter(|arg| !arg.starts_with("-psn_")))
            .collect()
    }

    pub fn open(&self, app: bool, relaunched: Option<window::Window>) -> Reply {
        let state_dir = self.app.state_dir();
        let start = if app {
            Some(self.app_start(relaunched)?)
        } else {
            None
        };
        Window::open(
            state_dir.window_layout(),
            |wake| {
                Box::new(Served {
                    state_dir: state_dir.clone(),
                    wake,
                })
            },
            start,
        )
        .map_err(|failed| usage(format!("the window did not open: {failed}")))?;
        Ok(String::new())
    }

    fn app_start(&self, relaunched: Option<window::Window>) -> Result<AppStart, Failure> {
        let here = Here::find().map_err(|why| usage(why.to_string()))?;
        let state_dir = self.app.state_dir();
        let program = std::env::current_exe().map_err(|why| usage(why.to_string()))?;
        let bundle = program
            .ancestors()
            .find(|up| up.extension().is_some_and(|ext| ext == "app"))
            .unwrap_or(&program);
        let refusal = Refusal::of(bundle, &here.dir.join("bin/ticket-workflow"));
        let around = AppAround::new(state_dir.clone(), &here);
        if refusal.is_none() {
            around.begin(relaunched.is_some());
        }
        Ok(AppStart {
            around: Box::new(around),
            refusal,
            relaunched: relaunched.map(|window| window == window::Window::Shown),
            state_dir: state_dir.to_path_buf(),
            program,
            checkout: here.app.is_none(),
        })
    }

    pub fn notify(json: &str) -> Reply {
        let banner = Banner::parse(json)
            .map_err(|why| usage(format!("the notification is not read: {why}")))?;
        Self::post(&banner)
    }

    #[cfg(target_os = "macos")]
    fn post(banner: &Banner) -> Reply {
        match Notifier::post(banner) {
            Posted::Done => Ok(String::new()),
            other => Err(refused(other.said())),
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn post(_banner: &Banner) -> Reply {
        Err(usage("notifications are posted by the Mac app only"))
    }

    pub fn icon(path: &str, size: Option<u32>) -> Reply {
        AppIcon::write_file(Path::new(path), size)
            .map_err(|failed| usage(format!("the app icon could not be written: {failed}")))?;
        Ok(String::new())
    }
}

struct Served {
    state_dir: StateDir,
    wake: Wake,
}

impl Served {
    fn request(action: CardAction) -> (&'static str, serde_json::Value) {
        match action {
            CardAction::AutoFix {
                repo, number, on, ..
            } => (
                "/api/action",
                json!({"action": "thread-autofix", "repo": repo, "pr": number, "on": on}),
            ),
            CardAction::AutoPush {
                repo, number, on, ..
            } => (
                "/api/action",
                json!({"action": "thread-autopush", "repo": repo, "pr": number, "on": on}),
            ),
            CardAction::Press {
                repo, number, word, ..
            } => (
                "/api/action",
                json!({"action": word, "repo": repo, "pr": number}),
            ),
            CardAction::Start { repo, number, .. } => (
                "/api/action",
                json!({"action": "thread-tell", "repo": repo, "pr": number, "do": "start"}),
            ),
            CardAction::Approve {
                repo, number, head, ..
            } => (
                "/api/approve",
                json!({"repo": repo, "pr": number, "head": head}),
            ),
            CardAction::Busy {
                repo,
                number,
                how,
                always,
                ..
            } => (
                "/api/action",
                json!({"action": "review-busy", "repo": repo, "pr": number, "how": how, "always": always}),
            ),
            CardAction::HeldMine { key } => ("/api/usage/mine", json!({"key": key})),
            CardAction::ReviewNow { repo, number, .. } => (
                "/api/action",
                json!({"action": "review-now", "repo": repo, "pr": number}),
            ),
            CardAction::ReviewResume {
                repo,
                number,
                force,
                ..
            } => (
                "/api/action",
                json!({"action": "review-resume", "repo": repo, "pr": number, "force": force}),
            ),
            CardAction::PrAutoReview {
                repo, number, on, ..
            } => (
                "/api/action",
                json!({"action": "pr-auto-review", "repo": repo, "pr": number, "on": on}),
            ),
            CardAction::Session {
                id,
                repo,
                pr,
                key,
                word,
            } => Self::session_request(&id, repo.as_deref(), pr, &key, &word),
            CardAction::Ticket {
                key,
                version,
                press,
            } => Self::ticket_request(&key, &version, press),
            CardAction::Mine {
                repo,
                number,
                press,
                ..
            } => {
                let pr = repo.parse().map_or_else(
                    |_| prw_types::PrKey::empty(number),
                    |name| prw_types::PrKey::new(name, number),
                );
                press.wire(&pr)
            }
            CardAction::RepoAutoReview { repo, on } => (
                "/api/action",
                json!({"action": if on { "repo-auto-review-on" } else { "repo-auto-review-off" }, "repo": repo}),
            ),
            CardAction::AutoReview { on } => (
                "/api/action",
                json!({"action": if on { "auto-review-on" } else { "auto-review-off" }}),
            ),
            CardAction::Queue { press } => press.wire(),
        }
    }

    fn panel_request(press: PanelPress) -> (&'static str, serde_json::Value) {
        let body = match press {
            PanelPress::PowerOn => json!({"action": ButtonWord::PowerOn.as_str()}),
            PanelPress::Shutdown { review: None } => {
                json!({"action": ButtonWord::Shutdown.as_str()})
            }
            PanelPress::Shutdown {
                review: Some(review),
            } => json!({"action": ButtonWord::Shutdown.as_str(), "review": review}),
            PanelPress::Interval { seconds } => {
                json!({"action": ButtonWord::Interval.as_str(), "seconds": seconds})
            }
            PanelPress::Switch { id, on } => {
                json!({"action": format!("{id}-{}", if on { "on" } else { "off" })})
            }
            PanelPress::PauseNoteSeen => json!({"action": ButtonWord::PauseNoteSeen.as_str()}),
            PanelPress::ProviderNoteSeen => {
                json!({"action": ButtonWord::ProviderNoteSeen.as_str()})
            }
            PanelPress::TakeWatcher => json!({"action": ButtonWord::TakeWatcher.as_str()}),
        };
        ("/api/action", body)
    }

    fn session_request(
        id: &str,
        repo: Option<&str>,
        pr: Option<prw_types::PrNumber>,
        key: &str,
        word: &str,
    ) -> (&'static str, serde_json::Value) {
        if word == Page::EXPORT {
            ("/api/terminal/export", json!({"session": id}))
        } else if word == ButtonWord::EndRogue.as_str() || word == ButtonWord::SessionEnd.as_str() {
            ("/api/action", json!({"action": word, "id": id}))
        } else if word == "ticket-stop" {
            let ticket = key.split('@').next().unwrap_or(key);
            ("/api/tickets/stop", json!({"key": ticket}))
        } else {
            (
                "/api/action",
                json!({"action": word, "repo": repo, "pr": pr}),
            )
        }
    }

    fn ticket_request(
        key: &str,
        version: &str,
        press: TicketPress,
    ) -> (&'static str, serde_json::Value) {
        let mut body = json!({"key": key, "version": version});
        let path = match press {
            TicketPress::Stop => "/api/tickets/stop",
            TicketPress::Start { full } => {
                if let Some(full) = full {
                    body["full"] = json!(full);
                }
                "/api/tickets/start"
            }
            TicketPress::Unclaim => "/api/tickets/unclaim",
            TicketPress::Mine => "/api/tickets/mine",
            TicketPress::JiraMove { point, yes } => {
                body["point"] = json!(point);
                body["yes"] = json!(yes);
                "/api/tickets/jiramove"
            }
            TicketPress::Auto { on } => {
                body["on"] = json!(on);
                "/api/tickets/auto"
            }
            TicketPress::Build => "/api/tickets/build",
            TicketPress::Answer { text } => {
                body["text"] = json!(text);
                "/api/tickets/answer"
            }
            TicketPress::Steps { does, step } => {
                body["does"] = json!(does);
                body["step"] = json!(step);
                "/api/tickets/steps"
            }
            TicketPress::Choose {
                id,
                question,
                choice,
            } => {
                body["id"] = json!(id);
                body["question"] = json!(question);
                body["choice"] = json!(choice);
                "/api/tickets/choose"
            }
        };
        (path, body)
    }
}

impl Served {
    fn on_thread<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&StateDir) -> T + Send + 'static,
    ) -> Receiver<T> {
        let state_dir = self.state_dir.clone();
        self.wake.on_thread(move || ask(&state_dir))
    }

    fn why(status: u16, body: &str) -> String {
        serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["message"].as_str().map(str::to_string))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("prw serve answered HTTP {status}"))
    }

    fn refusal(status: u16, body: &str) -> String {
        serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["line"].as_str().map(str::to_string))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Self::why(status, body))
    }

    fn accepted(status: u16, body: &str) -> Option<String> {
        let parsed = serde_json::from_str::<serde_json::Value>(body).ok()?;
        (status == 200 && parsed["ok"] == true)
            .then(|| parsed["message"].as_str().unwrap_or_default().to_string())
    }

    fn told(status: u16, raw: &str) -> Told {
        match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(body) => Told {
                ok: status == 200 && body["ok"] != json!(false),
                body,
            },
            Err(_) => Told::failed(&Self::why(status, raw)),
        }
    }

    fn kept_keys(body: &str) -> Option<BTreeMap<String, String>> {
        let answer = serde_json::from_str::<serde_json::Value>(body).ok()?;
        serde_json::from_value(answer["keys"].clone()).ok()
    }

    fn read<T: Send + 'static>(
        &self,
        path: String,
        what: &'static str,
        parse: fn(&str) -> Result<T, serde_json::Error>,
    ) -> Receiver<Result<T, String>> {
        self.on_thread(
            move |state_dir| match prw_serve::Serve::of(state_dir).get(&path) {
                Ok((200, body)) => {
                    parse(&body).map_err(|err| format!("could not read the {what} answer: {err}"))
                }
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn post(
        &self,
        path: &'static str,
        body: serde_json::Value,
    ) -> Receiver<Result<String, String>> {
        self.on_thread(move |state_dir| {
            match prw_serve::Serve::of(state_dir).post(path, &body.to_string()) {
                Ok((status, raw)) => {
                    Self::accepted(status, &raw).ok_or_else(|| Self::why(status, &raw))
                }
                Err(failure) => Err(failure.line),
            }
        })
    }
}

impl Prw for Served {
    fn check_now(&self) -> Receiver<Result<String, String>> {
        self.on_thread(|state_dir| {
            prw_serve::Serve::of(state_dir)
                .press(LoopButton::Run, false)
                .map(|said| said.trim_end().to_string())
                .map_err(|failure| failure.line)
        })
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/my-prs") {
                Ok((200, body)) => MyPrs::parse(&body)
                    .map_err(|err| format!("could not read My PRs answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.read("/api/reviews".into(), "PR reviews", Reviews::parse)
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.read("/api/queue".into(), "Review queue", QueueAnswer::parse)
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        self.read("/api/panel".into(), "menu-bar panel", PanelAnswer::parse)
    }

    fn panel_press(&self, press: PanelPress) -> Receiver<Result<String, String>> {
        let (path, body) = Self::panel_request(press);
        self.post(path, body)
    }

    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        self.read("/api/usage".into(), "Usage", UsageAnswer::parse)
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        self.read("/api/ui".into(), "look", Appearance::parse)
    }

    fn keep_look(&self, look: Appearance) -> Receiver<Result<String, String>> {
        self.post("/api/ui", look.body())
    }

    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        self.read("/api/update/line".into(), "update line", UpdateLine::parse)
    }

    fn merged(&self, repo: Option<String>) -> Receiver<Result<MergedAnswer, String>> {
        let path = match repo {
            Some(repo) => format!("/api/merged?repo={}", Query::encoded(&repo)),
            None => "/api/merged".into(),
        };
        self.read(path, "Merged", MergedAnswer::parse)
    }

    fn history(&self, open: bool) -> Receiver<Result<HistoryAnswer, String>> {
        self.read(
            format!("/api/history?open={}", u8::from(open)),
            "History",
            HistoryAnswer::parse,
        )
    }

    fn merged_press(&self, press: MergedPress) -> Receiver<Result<String, String>> {
        let prs = |list: Vec<MergedPr>| {
            let prs: Vec<_> = list
                .into_iter()
                .map(|one| json!({"repo": one.repo, "pr": one.pr}))
                .collect();
            json!({ "prs": prs })
        };
        let (path, body) = match press {
            MergedPress::Remove(one) => (
                "/api/merged/remove",
                json!({"repo": one.repo, "pr": one.pr}),
            ),
            MergedPress::Branch(one) => (
                "/api/merged/branch",
                json!({"repo": one.repo, "pr": one.pr}),
            ),
            MergedPress::Clear(list) => ("/api/merged/clear", prs(list)),
            MergedPress::Branches(list) => ("/api/merged/branches", prs(list)),
            MergedPress::Hand(one, step, ticked) => (
                "/api/merged/hand",
                json!({"repo": one.repo, "pr": one.pr, "step": step, "ticked": ticked}),
            ),
        };
        self.post(path, body)
    }

    fn recent(&self, ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        let path = format!("/api/recent?{}", ask.query());
        self.read(path, "Recent", RecentAnswer::parse)
    }

    fn update_now(&self) -> Receiver<Result<String, String>> {
        self.post("/api/update", json!({}))
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.post("/api/update/check", json!({}))
    }

    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        let path = format!("/api/whatsnew?at={}", Query::encoded(&version));
        self.read(path, "What's new", WhatsNew::parse)
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        let (path, body) = Self::request(action);
        self.post(path, body)
    }

    fn review_now(&self, pr: prw_types::PrKey) -> Receiver<Result<Pressed, String>> {
        let (path, body) = Self::request(CardAction::ReviewNow {
            key: String::new(),
            repo: pr.repo().to_string(),
            number: pr.number(),
        });
        self.on_thread(move |state_dir| {
            match prw_serve::Serve::of(state_dir).post(path, &body.to_string()) {
                Ok((status, raw)) if Self::accepted(status, &raw).is_some() => Pressed::parse(&raw)
                    .map_err(|err| format!("could not read the Review now answer: {err}")),
                Ok((status, raw)) => Err(Self::refusal(status, &raw)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/repos/seen") {
                Ok((200, body)) => SeenRepo::parse(&body).map_err(|err| err.to_string()),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>> {
        self.post("/api/repos/add", json!({"repo": repo}))
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/settings") {
                Ok((200, body)) => Accounts::parse(&body)
                    .map_err(|err| format!("could not read Settings answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        self.read("/api/settings/fields".into(), "Settings", Fields::parse)
    }

    fn fields_found(&self, find: String) -> Receiver<Result<Fields, String>> {
        let path = if find.trim().is_empty() {
            "/api/settings/fields".to_string()
        } else {
            format!("/api/settings/fields?find={}", Query::encoded(find.trim()))
        };
        self.read(path, "Settings", Fields::parse)
    }

    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/set", json!({"key": key, "value": value}))
    }

    fn save_github_token(&self, host: String, token: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/github/token",
            json!({"host": host, "token": token}),
        )
    }

    fn sign_in_target(&self, target: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/sign-in", json!({"target": target}))
    }

    fn send_sign_in_code(&self, target: String, code: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/sign-in/code",
            json!({"target": target, "code": code}),
        )
    }

    fn send_sign_in_enter(&self, target: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/sign-in/code",
            json!({"target": target, "enter": true}),
        )
    }

    fn cancel_sign_in(&self, target: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/sign-in/cancel", json!({"target": target}))
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        self.on_thread(|state_dir| {
            match prw_serve::Serve::of(state_dir).post("/api/settings/github/access", "{}") {
                Ok((200, body)) => Access::parse(&body)
                    .map_err(|err| format!("could not read GitHub access answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    fn test_jira(
        &self,
        site: String,
        email: String,
        token: String,
    ) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/jira/test",
            json!({"site": site, "email": email, "token": token}),
        )
    }

    fn save_jira_login(&self, email: String, token: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/jira/login",
            json!({"email": email, "token": token}),
        )
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/keys") {
                Ok((200, body)) => Self::kept_keys(&body)
                    .ok_or_else(|| "could not read the keys answer".to_string()),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.post("/api/keys", json!({"keys": keys}))
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/welcome") {
                Ok((200, body)) => Welcome::parse(&body)
                    .map_err(|err| format!("could not read Welcome answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn tickets(&self, read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        self.on_thread(move |state_dir| {
            let serve = prw_serve::Serve::of(state_dir);
            let answer = match read {
                TicketsRead::Kept => serve.get("/api/tickets"),
                TicketsRead::Opened => serve.post("/api/tickets/read", "{}"),
                TicketsRead::Now => serve.post("/api/tickets/read", r#"{"now": true}"#),
            };
            match answer {
                Ok((200, body)) => Tickets::parse(&body)
                    .map_err(|err| format!("could not read the tickets answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/errors") {
                Ok((200, body)) => ErrorsAnswer::parse(&body)
                    .map_err(|err| format!("could not read the errors answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn acknowledge_errors(&self, which: Acknowledge) -> Receiver<Result<String, String>> {
        self.post("/api/errors/acknowledge", which.body())
    }

    fn health(&self, fresh: bool) -> Receiver<Result<Health, String>> {
        let path = if fresh {
            "/api/health?fresh=1"
        } else {
            "/api/health"
        };
        self.on_thread(
            move |state_dir| match prw_serve::Serve::of(state_dir).get(path) {
                Ok((200, body)) => Health::parse(&body)
                    .map_err(|err| format!("could not read the Health answer: {err}")),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    fn activity(&self, ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        let path = format!("/api/activity?{}", ask.query());
        self.read(path, "Activity", ActivityAnswer::parse)
    }

    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        let path = format!("/api/logs?{}", ask.query());
        self.read(path, "Logs", LogsAnswer::parse)
    }

    fn sessions(&self, page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        let path = format!("/api/sessions?page={page}");
        self.read(path, "Sessions", SessionsAnswer::parse)
    }

    fn session_screen(&self, id: String, since: String) -> Receiver<Result<Screen, String>> {
        let path = format!(
            "/api/sessions/screen?id={}&since={}",
            Query::encoded(&id),
            Query::encoded(&since)
        );
        self.read(path, "session screen", Screen::parse)
    }

    fn session_size(
        &self,
        id: String,
        cols: u16,
        rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        let body = json!({"id": id, "cols": cols, "rows": rows}).to_string();
        self.on_thread(move |state_dir| {
            match prw_serve::Serve::of(state_dir).post("/api/sessions/size", &body) {
                Ok((200, raw)) => ScreenSize::parse_was(&raw)
                    .map_err(|err| format!("could not read the session size answer: {err}")),
                Ok((status, raw)) => Err(Self::why(status, &raw)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    fn session_keys(&self, id: String, keys: String) -> Receiver<Result<String, String>> {
        self.post("/api/sessions/keys", json!({"id": id, "keys": keys}))
    }

    fn stages(&self, key: String) -> Receiver<Result<StagesAnswer, String>> {
        let path = match (key.strip_prefix(TICKET), key.strip_prefix(REVIEW)) {
            (Some(ticket), _) => format!("/api/stages?ticket={}", Query::encoded(ticket)),
            (None, review) => {
                let pr = review.unwrap_or(&key);
                let (repo, number) = pr.split_once('#').unwrap_or((pr, ""));
                let (repo, number) = (Query::encoded(repo), Query::encoded(number));
                let one = if review.is_some() { "&review=1" } else { "" };
                format!("/api/stages?repo={repo}&number={number}{one}")
            }
        };
        self.read(path, "Stages", StagesAnswer::parse)
    }

    fn rebase_ask(&self, keys: Vec<String>) -> Receiver<Result<RebaseFacts, String>> {
        self.on_thread(move |state_dir| {
            let body = json!({"action": "rebase-now", "prs": keys, "ask": true}).to_string();
            match prw_serve::Serve::of(state_dir).post("/api/action", &body) {
                Ok((200, raw)) if Self::accepted(200, &raw).is_some() => RebaseFacts::parse(&raw)
                    .map_err(|err| format!("could not read the Rebase answer: {err}")),
                Ok((status, raw)) => Err(Self::why(status, &raw)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    fn claim_ask(&self, key: String) -> Receiver<Result<ClaimQuestion, String>> {
        self.on_thread(move |state_dir| {
            let body = json!({"key": key, "ask": true}).to_string();
            match prw_serve::Serve::of(state_dir).post("/api/tickets/unclaim", &body) {
                Ok((200, raw)) if Self::accepted(200, &raw).is_some() => ClaimQuestion::parse(&raw)
                    .map_err(|err| format!("could not read the Claim answer: {err}")),
                Ok((status, raw)) => Err(Self::why(status, &raw)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    fn comments(&self, key: String) -> Receiver<Result<Comments, String>> {
        let path = format!("/api/tickets/comments?key={}", Query::encoded(&key));
        self.read(path, "comments", Comments::parse)
    }

    fn reveal(&self, reveal: Reveal) -> Receiver<Result<String, String>> {
        self.post("/api/action", reveal.body())
    }

    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.on_thread(move |state_dir| {
            #[cfg(feature = "dev")]
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(state_dir) {
                if let Some(told) = dev.handle_read(&path) {
                    return told;
                }
            }
            match prw_serve::Serve::of(state_dir).get(&path) {
                Ok((status, raw)) => Self::told(status, &raw),
                Err(failure) => Told::failed(&failure.line),
            }
        })
    }

    fn tool_post(&self, path: String, body: serde_json::Value) -> Receiver<Told> {
        self.on_thread(move |state_dir| {
            #[cfg(feature = "dev")]
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(state_dir) {
                if let Some(told) = dev.handle_post(&path, &body) {
                    return told;
                }
            }
            match prw_serve::Serve::of(state_dir).post(&path, &body.to_string()) {
                Ok((status, raw)) => Self::told(status, &raw),
                Err(failure) => Told::failed(&failure.line),
            }
        })
    }

    fn changes(&self) -> Option<Receiver<()>> {
        let (send, receive) = std::sync::mpsc::channel();
        let state_dir = self.state_dir.clone();
        let wake = self.wake.clone();
        std::thread::spawn(move || loop {
            let mut closed = false;
            let _ = prw_serve::Serve::of(&state_dir).watch_stream(|_| {
                if send.send(()).is_ok() {
                    wake.now();
                    true
                } else {
                    closed = true;
                    false
                }
            });
            if closed {
                break;
            }
            if send.send(()).is_err() {
                break;
            }
            std::thread::sleep(prw_types::clock::real(0.5));
        });
        Some(receive)
    }

    fn draw_lag(&self, key: &str, state: &str, gap_secs: i64) {
        let (key, state) = (key.to_string(), state.to_string());
        self.on_thread(move |state_dir| Self::record_draw_lag(state_dir, &key, &state, gap_secs));
    }
}

impl Served {
    pub(crate) fn record_draw_lag(state_dir: &StateDir, key: &str, state: &str, gap_secs: i64) {
        tracing::info!(target: "spans", span = "window.lag", ms = gap_secs * 1000, key, state);
        prw_core::log::Logs::new(state_dir).line(
            prw_core::log::ACTIONS,
            &format!("draw lag: {key} {state} {gap_secs} s"),
        );
        if gap_secs > 2 {
            let mut report = prw_errors::Report::new(
                "draw lag",
                "warning",
                &format!("The window showed {key} {state} {gap_secs} s late"),
            );
            report.reporter = "PR Watch".into();
            let _ = report.send(state_dir);
        }
    }
}

#[cfg(test)]
#[path = "tests/windowwords.rs"]
mod tests;
