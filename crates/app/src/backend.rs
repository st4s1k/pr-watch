use crate::localterminal::LocalTerminal;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Arc;

use prw_action::action::{ButtonWord, LoopButton};
use prw_answers::whatsnew::WhatsNewAsk;
use prw_backend::historyroutes::HistoryRoutes;
use prw_backend::reports::Reports;
use prw_backend::updatepress::UpdatePress;
use prw_backend::usagepress::UsagePress;
use prw_backend::{AppRuntime, Backend};
use prw_sessions::page::Page;
use prw_types::statedir::StateDir;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::claimask::ClaimQuestion;
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal};
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::Health;
use prw_window::history::HistoryAnswer;
use prw_window::layout::LayoutStore;
use prw_window::logs::{LogsAnswer, LogsAsk};
use prw_window::merged::{MergedAnswer, MergedPr, MergedPress};
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
#[cfg(feature = "dev")]
use prw_window::profile::ProfileStore;
use prw_window::prw::{CardAction, Prw, ReadFileError, TicketPress, Told};
use prw_window::query::Query;
use prw_window::queue::QueueAnswer;
use prw_window::rebaseask::RebaseFacts;
use prw_window::recent::{RecentAnswer, RecentAsk};
use prw_window::reviewnow::Pressed;
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, ScreenSize, SessionsAnswer};
use prw_window::stages::{StagesAnswer, REVIEW, TICKET};
use prw_window::terminaldata::{TerminalError, TerminalFolder, TerminalSnapshot};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::updateline::{InstallDone, UpdateLine};
use prw_window::usage::UsageAnswer;
use prw_window::wake::Wake;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use serde_json::{json, Value};

pub struct BackendPrw {
    pub(crate) runtime: Arc<AppRuntime>,
    pub(crate) wake: Wake,
    terminal: LocalTerminal,
}

impl BackendPrw {
    pub fn new(runtime: Arc<AppRuntime>, wake: Wake) -> Self {
        let terminal = LocalTerminal::new(runtime.state_dir.clone(), wake.clone());
        Self {
            runtime,
            wake,
            terminal,
        }
    }

    fn word_press(
        word: &str,
        repo: &str,
        number: prw_types::PrNumber,
        auto: bool,
    ) -> (&'static str, Value) {
        let mut body = json!({"action": word, "repo": repo, "pr": number});
        if auto {
            body["auto"] = json!(true);
        }
        ("/api/action", body)
    }

    pub(crate) fn request(action: CardAction) -> (&'static str, Value) {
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
                repo,
                number,
                word,
                auto,
                ..
            } => Self::word_press(&word, &repo, number, auto),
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
            CardAction::HeldMine { key } => ("", json!({"key": key})),
            CardAction::ReviewNow {
                repo, number, auto, ..
            } => Self::word_press("review-now", &repo, number, auto),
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

    fn panel_request(press: PanelPress) -> (&'static str, Value) {
        let body = match press {
            PanelPress::PowerOn => json!({"action": ButtonWord::PowerOn.as_str()}),
            PanelPress::Shutdown { review: None } => {
                json!({"action": ButtonWord::Shutdown.as_str()})
            }
            PanelPress::Shutdown {
                review: Some(review),
            } => json!({"action": ButtonWord::Shutdown.as_str(), "review": review}),
            PanelPress::Interval { after, seconds } => {
                let mut body = json!({"action": ButtonWord::Interval.as_str(), "seconds": seconds});
                if after {
                    body["after"] = json!(true);
                }
                body
            }
            PanelPress::Hours { from, to, on } => {
                let mut body =
                    json!({"action": ButtonWord::Hours.as_str(), "from": from, "to": to});
                if let Some(on) = on {
                    body["on"] = json!(on);
                }
                body
            }
            PanelPress::Switch { id, on } => {
                json!({"action": format!("{id}-{}", if on { "on" } else { "off" })})
            }
            PanelPress::PauseNoteSeen => json!({"action": ButtonWord::PauseNoteSeen.as_str()}),
            PanelPress::ProviderNoteSeen => {
                json!({"action": ButtonWord::ProviderNoteSeen.as_str()})
            }
            PanelPress::DismissPlusMigration => {
                json!({"action": ButtonWord::MigrationPlusDismiss.as_str()})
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
    ) -> (&'static str, Value) {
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

    fn ticket_request(key: &str, version: &str, press: TicketPress) -> (&'static str, Value) {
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
            TicketPress::QuestionDismiss { id } => {
                body["id"] = json!(id);
                "/api/tickets/question-dismiss"
            }
        };
        (path, body)
    }

    fn on_thread<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&Arc<AppRuntime>) -> T + Send + 'static,
    ) -> Receiver<T> {
        let runtime = Arc::clone(&self.runtime);
        self.wake.on_thread(move || ask(&runtime))
    }

    fn why(status: u16, body: &Value) -> String {
        body["message"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map_or_else(|| format!("the app answered {status}"), str::to_string)
    }

    fn refusal(status: u16, body: &Value) -> String {
        body["line"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map_or_else(|| Self::why(status, body), str::to_string)
    }

    fn accepted(status: u16, body: &Value) -> Option<String> {
        (status == 200 && body["ok"] == true)
            .then(|| body["message"].as_str().unwrap_or_default().to_string())
    }

    fn told(status: u16, body: Value) -> Told {
        Told {
            ok: status == 200 && body["ok"] != json!(false),
            body,
        }
    }

    fn kept_keys(body: &Value) -> Option<BTreeMap<String, String>> {
        serde_json::from_value(body["keys"].clone()).ok()
    }

    fn read<T: Send + 'static>(
        &self,
        path: String,
        what: &'static str,
        parse: fn(&str) -> Result<T, serde_json::Error>,
    ) -> Receiver<Result<T, String>> {
        self.on_thread(move |rt| {
            let (status, body) = Backend::get(rt, &path);
            if status == 200 {
                parse(&body.to_string())
                    .map_err(|err| format!("could not read the {what} answer: {err}"))
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn read_slice<T: Send + 'static>(
        &self,
        pick: fn(&prw_backend::slices::Slices) -> Value,
        fallback: &'static str,
        what: &'static str,
        parse: fn(&str) -> Result<T, serde_json::Error>,
    ) -> Receiver<Result<T, String>> {
        self.read_slice_fresh(pick, |_, slice| slice, fallback, what, parse)
    }

    fn read_slice_fresh<T: Send + 'static>(
        &self,
        pick: fn(&prw_backend::slices::Slices) -> Value,
        fresh: fn(&StateDir, Value) -> Value,
        fallback: &'static str,
        what: &'static str,
        parse: fn(&str) -> Result<T, serde_json::Error>,
    ) -> Receiver<Result<T, String>> {
        self.on_thread(move |rt| {
            let slice = fresh(&rt.state_dir, pick(&rt.slices.load()));
            if !slice.is_null() {
                return parse(&slice.to_string())
                    .map_err(|err| format!("could not read the {what} answer: {err}"));
            }
            let (status, body) = Backend::get(rt, fallback);
            if status == 200 {
                parse(&body.to_string())
                    .map_err(|err| format!("could not read the {what} answer: {err}"))
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn post(&self, path: &'static str, body: Value) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            let (status, raw) = Backend::post(rt, path, &body);
            Self::accepted(status, &raw).ok_or_else(|| Self::why(status, &raw))
        })
    }

    fn post_install(
        &self,
        path: &'static str,
        body: Value,
    ) -> Receiver<Result<InstallDone, String>> {
        self.on_thread(move |rt| {
            let (status, raw) = Backend::post(rt, path, &body);
            let message = Self::accepted(status, &raw).ok_or_else(|| Self::why(status, &raw))?;
            let installed_app = raw["installedApp"].as_str().map(std::path::PathBuf::from);
            Ok(InstallDone {
                message,
                installed_app,
            })
        })
    }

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

impl Prw for BackendPrw {
    fn check_now(&self) -> Receiver<Result<String, String>> {
        self.post(
            "/api/action",
            json!({"action": LoopButton::Run.word().as_str()}),
        )
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        self.read_slice_fresh(
            |s| s.my_prs.clone(),
            prw_backend::slices::Slices::config_stamped,
            "/api/my-prs",
            "My PRs",
            MyPrs::parse,
        )
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.read_slice(
            |s| s.reviews.clone(),
            "/api/reviews",
            "PR reviews",
            Reviews::parse,
        )
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.read_slice(
            |s| s.queue.clone(),
            "/api/queue",
            "Review queue",
            QueueAnswer::parse,
        )
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        self.read_slice(
            |s| s.panel.clone(),
            "/api/panel",
            "menu-bar panel",
            PanelAnswer::parse,
        )
    }

    fn panel_press(&self, press: PanelPress) -> Receiver<Result<String, String>> {
        let (path, body) = Self::panel_request(press);
        self.post(path, body)
    }

    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        self.on_thread(|rt| {
            Ok(
                UsagePress::usage_typed(&rt.state_dir, &*rt.parts).unwrap_or_else(|r| {
                    UsageAnswer {
                        ok: false,
                        message: r.words,
                        ..UsageAnswer::default()
                    }
                }),
            )
        })
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        self.read_slice(
            |s| {
                if s.ui.is_null() {
                    Value::Null
                } else {
                    json!({"ui": s.ui})
                }
            },
            "/api/ui",
            "look",
            Appearance::parse,
        )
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
        self.on_thread(move |rt| {
            HistoryRoutes::history_typed(&rt.state_dir, &rt.registry, &*rt.parts, Some(rt), open)
                .map_err(|r| r.words)
        })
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

    fn update_now(&self) -> Receiver<Result<InstallDone, String>> {
        self.post_install("/api/update", json!({}))
    }

    fn update_now_edition(&self, edition: Option<String>) -> Receiver<Result<InstallDone, String>> {
        let body = match edition {
            Some(edition) => json!({"edition": edition}),
            None => json!({}),
        };
        self.post_install("/api/update", body)
    }

    fn install_plus(&self) -> Receiver<Result<InstallDone, String>> {
        self.post_install("/api/update/plus", json!({}))
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.post("/api/update/check", json!({}))
    }

    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        self.on_thread(move |rt| {
            Ok(UpdatePress::whatsnew_typed(
                &*rt.parts,
                &WhatsNewAsk::At(version),
            ))
        })
    }

    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        if let CardAction::HeldMine { key } = action {
            return self.on_thread(move |rt| {
                let pr = key
                    .parse::<prw_types::prkey::PrKey>()
                    .ok()
                    .filter(|pr| !pr.repo().is_empty())
                    .ok_or_else(|| "no PR named".to_string())?;
                UsagePress::open_mine_typed(rt, &pr).map_err(|r| r.words)
            });
        }
        let (path, body) = Self::request(action);
        self.post(path, body)
    }

    fn review_now(&self, pr: prw_types::PrKey, auto: bool) -> Receiver<Result<Pressed, String>> {
        let (path, body) = Self::request(CardAction::ReviewNow {
            key: String::new(),
            repo: pr.repo().to_string(),
            number: pr.number(),
            auto,
        });
        self.on_thread(move |rt| {
            let (status, raw) = Backend::post(rt, path, &body);
            if Self::accepted(status, &raw).is_some() {
                Pressed::parse(&raw.to_string())
                    .map_err(|err| format!("could not read the Review now answer: {err}"))
            } else {
                Err(Self::refusal(status, &raw))
            }
        })
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        self.on_thread(|rt| {
            let (status, body) = Backend::get(rt, "/api/repos/seen");
            if status == 200 {
                SeenRepo::parse(&body.to_string()).map_err(|err| err.to_string())
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>> {
        self.post("/api/repos/add", json!({"repo": repo}))
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        self.read("/api/settings".into(), "Settings", Accounts::parse)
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
        self.on_thread(|rt| {
            let (status, body) = Backend::post(rt, "/api/settings/github/access", &json!({}));
            if status == 200 {
                Access::parse(&body.to_string())
                    .map_err(|err| format!("could not read GitHub access answer: {err}"))
            } else {
                Err(Self::why(status, &body))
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
        self.on_thread(|rt| {
            let (status, body) = Backend::get(rt, "/api/keys");
            if status == 200 {
                Self::kept_keys(&body).ok_or_else(|| "could not read the keys answer".to_string())
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.post("/api/keys", json!({"keys": keys}))
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        self.read("/api/welcome".into(), "Welcome", Welcome::parse)
    }

    fn tickets(&self, read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        self.on_thread(move |rt| {
            let (status, body) = match read {
                TicketsRead::Kept => Backend::get(rt, "/api/tickets"),
                TicketsRead::Opened => Backend::post(rt, "/api/tickets/read", &json!({})),
                TicketsRead::Now => Backend::post(rt, "/api/tickets/read", &json!({"now": true})),
            };
            if status == 200 {
                Tickets::parse(&body.to_string())
                    .map_err(|err| format!("could not read the tickets answer: {err}"))
            } else {
                Err(Self::why(status, &body))
            }
        })
    }

    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        self.on_thread(|rt| {
            Reports::errors_typed(&rt.state_dir)
                .map(|panel| panel.answer)
                .map_err(|r| r.words)
        })
    }

    fn acknowledge_errors(&self, which: Acknowledge) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            Reports::acknowledge_typed(rt, &which)
                .map(|panel| panel.message.unwrap_or_default())
                .map_err(|r| r.words)
        })
    }

    fn health(&self, fresh: bool) -> Receiver<Result<Health, String>> {
        self.on_thread(move |rt| {
            Ok(Reports::health_typed(&rt.state_dir, &rt.registry, &*rt.parts, fresh).health)
        })
    }

    fn activity(&self, ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        self.on_thread(move |rt| Ok(Reports::activity_typed(&rt.state_dir, &ask)))
    }

    fn undo_learned(&self, rev_id: String) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| Reports::learned_undo_typed(rt, &rev_id).map_err(|r| r.words))
    }

    fn promote_learned(&self, rev_id: String, accept: bool) -> Receiver<Result<String, String>> {
        self.on_thread(move |rt| {
            Reports::learned_promote_typed(rt, &rev_id, accept).map_err(|r| r.words)
        })
    }

    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        self.on_thread(move |rt| {
            Reports::logs_sheet_typed(&rt.state_dir, &ask).map_err(|r| r.words)
        })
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
        let body = json!({"id": id, "cols": cols, "rows": rows});
        self.on_thread(move |rt| {
            let (status, raw) = Backend::post(rt, "/api/sessions/size", &body);
            if status == 200 {
                ScreenSize::parse_was(&raw.to_string())
                    .map_err(|err| format!("could not read the session size answer: {err}"))
            } else {
                Err(Self::why(status, &raw))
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
        self.on_thread(move |rt| {
            let body = json!({"action": "rebase-now", "prs": keys, "ask": true});
            let (status, raw) = Backend::post(rt, "/api/action", &body);
            if status == 200 && Self::accepted(status, &raw).is_some() {
                RebaseFacts::parse(&raw.to_string())
                    .map_err(|err| format!("could not read the Rebase answer: {err}"))
            } else {
                Err(Self::why(status, &raw))
            }
        })
    }

    fn claim_ask(&self, key: String) -> Receiver<Result<ClaimQuestion, String>> {
        self.on_thread(move |rt| {
            let body = json!({"key": key, "ask": true});
            let (status, raw) = Backend::post(rt, "/api/tickets/unclaim", &body);
            if status == 200 && Self::accepted(status, &raw).is_some() {
                ClaimQuestion::parse(&raw.to_string())
                    .map_err(|err| format!("could not read the Claim answer: {err}"))
            } else {
                Err(Self::why(status, &raw))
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
        self.on_thread(move |rt| {
            #[cfg(feature = "dev")]
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(&rt.state_dir) {
                if let Some(told) = dev.handle_read(&path) {
                    return told;
                }
            }
            let (status, body) = Backend::get(rt, &path);
            Self::told(status, body)
        })
    }

    fn tool_post(&self, path: String, body: Value) -> Receiver<Told> {
        self.on_thread(move |rt| {
            #[cfg(feature = "dev")]
            if let Some(dev) = crate::devchat::DevChatApi::for_tools(&rt.state_dir) {
                if let Some(told) = dev.handle_post(&path, &body) {
                    return told;
                }
            }
            let (status, reply) = Backend::post(rt, &path, &body);
            Self::told(status, reply)
        })
    }

    fn changes(&self) -> Option<Receiver<()>> {
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        let wake = self.wake.clone();
        self.runtime.set_change_hook(Arc::new(move || {
            let _ = send.try_send(());
            wake.now();
        }));
        Some(receive)
    }

    fn draw_lag(&self, key: &str, state: &str, gap_secs: i64) {
        let (key, state) = (key.to_string(), state.to_string());
        self.on_thread(move |rt| Self::record_draw_lag(&rt.state_dir, &key, &state, gap_secs));
    }

    fn drawn(&self) {
        self.runtime.drawn();
    }

    fn read_file(&self, path: PathBuf) -> Receiver<Result<Vec<u8>, ReadFileError>> {
        self.wake
            .on_thread(move || std::fs::read(&path).map_err(|why| ReadFileError(why.to_string())))
    }

    fn layout_store(&self, path: PathBuf) -> Box<dyn LayoutStore> {
        Box::new(crate::layoutstore::FileLayoutStore::new(path))
    }

    #[cfg(feature = "dev")]
    fn profile_store(&self, path: PathBuf) -> Box<dyn ProfileStore> {
        Box::new(crate::profilestore::FileProfileStore(path))
    }

    fn terminal_spawn(&self, cwd: PathBuf, size: ScreenSize) -> Result<u64, TerminalError> {
        self.terminal.spawn(&cwd, size)
    }

    fn terminal_write(&self, id: u64, bytes: Vec<u8>) {
        self.terminal.write(id, bytes);
    }

    fn terminal_resize(&self, id: u64, size: ScreenSize) {
        self.terminal.resize(id, size);
    }

    fn terminal_clear(&self, id: u64) {
        self.terminal.clear(id);
    }

    fn terminal_close(&self, id: u64) {
        self.terminal.close(id);
    }

    fn terminal_close_all(&self) {
        self.terminal.close_all();
    }

    fn terminal_snapshot(&self, id: u64, since_version: Option<u64>) -> Option<TerminalSnapshot> {
        self.terminal.snapshot(id, since_version)
    }

    fn terminal_folders(&self) -> Vec<TerminalFolder> {
        self.terminal.folders()
    }
}

#[cfg(test)]
#[path = "tests/backend.rs"]
mod tests;
