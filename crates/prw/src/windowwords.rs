//! `prw window`: the egui window of PR Watch. It reads state through `prw serve`, as the page does, and presses its buttons
//! the same way; it keeps no state of its own but the layout of its panes (`StateDir::window_layout`).
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::mpsc::Receiver;

use prw_core::action::{ButtonWord, LoopButton, Word};
use prw_core::here::Here;
use prw_core::open;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, usage, Failure, Reply};
use prw_sessions::page::Page;
use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::appstart::AppStart;
use prw_window::banner::Banner;
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal};
use prw_window::expand::Comments;
use prw_window::fields::Fields;
use prw_window::health::Health;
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
    /// The call the app's own program (`PR Watch`, in `Contents/MacOS`, where the system starts it with no word) got, as the
    /// window as the app. A word it is given (`window notify`) is run as it is.
    pub fn as_the_app(program: Option<&std::ffi::OsStr>, raw: Vec<String>) -> Vec<String> {
        let own = program
            .and_then(|program| Path::new(program).file_name())
            .is_some_and(|name| name == "PR Watch");
        if !own || raw.first().and_then(|first| Word::parse(first)).is_some() {
            return raw;
        }
        ["window".to_string(), "--app".to_string()]
            .into_iter()
            .chain(raw.into_iter().filter(|arg| !arg.starts_with("-psn_")))
            .collect()
    }

    /// Opens the window and answers when it is closed. `app`: it is the PR Watch app, which `PR Watch.app` starts so.
    /// `relaunched`: an update's swap or a crash opened the app again, in the background, its window as it was.
    pub fn open(&self, app: bool, relaunched: Option<open::Window>) -> Reply {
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

    /// What the PR Watch app needs around its window. A copy that must not start (on the disk image, with no program) says why
    /// and starts nothing.
    fn app_start(&self, relaunched: Option<open::Window>) -> Result<AppStart, Failure> {
        let here = Here::find().map_err(|why| usage(why.to_string()))?;
        let state_dir = self.app.state_dir();
        let program = std::env::current_exe().map_err(|why| usage(why.to_string()))?;
        let bundle = program
            .ancestors()
            .find(|up| up.extension().is_some_and(|ext| ext == "app"))
            .unwrap_or(&program);
        let refusal = Refusal::of(bundle, &here.dir.join("bin/prw"));
        let around = AppAround::new(state_dir.clone(), &here);
        if refusal.is_none() {
            around.begin(relaunched.is_some());
        }
        Ok(AppStart {
            around: Box::new(around),
            refusal,
            relaunched: relaunched.map(|window| window == open::Window::Shown),
            state_dir: state_dir.to_path_buf(),
            program,
            checkout: here.app.is_none(),
        })
    }

    /// `window notify <json>`: one notification in the app's name (a Mac's; the app's bundle is what the system knows it by).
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

    /// Writes PR Watch's app icon to `path` (`.icns`, `.ico`, or `.png`).
    pub fn icon(path: &str, size: Option<u32>) -> Reply {
        AppIcon::write_file(Path::new(path), size)
            .map_err(|failed| usage(format!("the app icon could not be written: {failed}")))?;
        Ok(String::new())
    }
}

/// The window's door to `prw`: a button it presses is the page's, answered by the running `prw serve`.
struct Served {
    state_dir: StateDir,
    wake: Wake,
}

impl Served {
    /// The address and the body of the page's own press that a card action is.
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
            CardAction::Session { id, repo, pr, word } => Self::session_request(id, repo, pr, word),
            CardAction::Ticket {
                key,
                version,
                press,
            } => Self::ticket_request(key, version, press),
            CardAction::Mine {
                repo,
                number,
                press,
                ..
            } => press.wire(&repo, number),
            CardAction::RepoAutoReview { repo, on } => (
                "/api/action",
                json!({"action": if on { "repo-auto-review-on" } else { "repo-auto-review-off" }, "repo": repo}),
            ),
        }
    }

    /// The address and the body of the page's own press that a press of the menu-bar panel is: Power on and Shut down (with
    /// what a review that runs does), the check interval, and a switch by its word, `<id>-on` or `<id>-off`.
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
            PanelPress::TakeWatcher => json!({"action": ButtonWord::TakeWatcher.as_str()}),
        };
        ("/api/action", body)
    }

    /// The address and the body of the page's own press on a Sessions row: Export names the session, End it the host's
    /// window (`id` is the same), and Stop and End session name the review's PR.
    fn session_request(
        id: String,
        repo: Option<String>,
        pr: Option<u32>,
        word: String,
    ) -> (&'static str, serde_json::Value) {
        if word == Page::EXPORT {
            ("/api/terminal/export", json!({"session": id}))
        } else if word == ButtonWord::EndRogue.as_str() {
            ("/api/action", json!({"action": word, "id": id}))
        } else {
            (
                "/api/action",
                json!({"action": word, "repo": repo, "pr": pr}),
            )
        }
    }

    /// The address and the body of the web page's own ticket press (it sends `{key, version, ...more}` to
    /// `/api/tickets/<act>`): `full` only when Start's dialog picked it, `{point, yes}` of a Jira move, `{on}` of the switch, `{text}` of an answer, `{id, question, choice}` of a choice.
    fn ticket_request(
        key: String,
        version: String,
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
    /// Runs `ask` on a thread of its own, so the window keeps drawing, and gives the receiver what it answers.
    fn on_thread<T: Send + 'static>(
        &self,
        ask: impl FnOnce(&StateDir) -> T + Send + 'static,
    ) -> Receiver<T> {
        let state_dir = self.state_dir.clone();
        self.wake.on_thread(move || ask(&state_dir))
    }

    /// What `prw serve` says in an answer's `message`, else that it answered HTTP `status`.
    fn why(status: u16, body: &str) -> String {
        serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["message"].as_str().map(str::to_string))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("prw serve answered HTTP {status}"))
    }

    /// Why `prw serve` refused a press of a card: its `line`, the words without the PR's name (the card is of that PR), else
    /// what `why` says.
    fn refusal(status: u16, body: &str) -> String {
        serde_json::from_str::<serde_json::Value>(body)
            .ok()
            .and_then(|v| v["line"].as_str().map(str::to_string))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| Self::why(status, body))
    }

    /// `prw`'s words when `prw serve` accepted a press (`ok` with a 200); None when it did not.
    fn accepted(status: u16, body: &str) -> Option<String> {
        let parsed = serde_json::from_str::<serde_json::Value>(body).ok()?;
        (status == 200 && parsed["ok"] == true)
            .then(|| parsed["message"].as_str().unwrap_or_default().to_string())
    }

    /// The answer of a tool: its JSON, done when it was a 200 that does not say `ok: false`; a body that is no JSON says why.
    fn told(status: u16, raw: &str) -> Told {
        match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(body) => Told {
                ok: status == 200 && body["ok"] != json!(false),
                body,
            },
            Err(_) => Told::failed(Self::why(status, raw)),
        }
    }

    /// The changed keys in a `GET /api/keys` answer; none when it does not read.
    fn kept_keys(body: &str) -> Option<BTreeMap<String, String>> {
        let answer = serde_json::from_str::<serde_json::Value>(body).ok()?;
        serde_json::from_value(answer["keys"].clone()).ok()
    }

    /// A GET to `prw serve` on a thread of its own, its 200 body read by `parse`. A body that does not read says "could not
    /// read the `what` answer"; any other answer says its message, and no `prw serve` running says why.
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

    /// A POST to `prw serve` on a thread of its own: `prw`'s words, or why it did not do it.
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
    /// The page's Check now: `prw run`, on a thread of its own so the window keeps drawing. The answer is what `prw run`
    /// says, or why it could not.
    fn check_now(&self) -> Receiver<String> {
        self.on_thread(|state_dir| {
            match prw_serve::Serve::of(state_dir).press(LoopButton::Run, false) {
                Ok(said) => said.trim_end().to_string(),
                Err(failure) => failure.line,
            }
        })
    }

    /// Reads `GET /api/my-prs` from the running `prw serve` on its own thread; 200 is parsed, anything else gives its line.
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

    /// Reads `GET /api/reviews` from the running `prw serve` on its own thread: the open PRs of others in their bands, or
    /// why not.
    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        self.read("/api/reviews".into(), "PR reviews", Reviews::parse)
    }

    /// Reads `GET /api/queue` from the running `prw serve` on its own thread: the Review queue's two queues, or why not.
    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        self.read("/api/queue".into(), "Review queue", QueueAnswer::parse)
    }

    /// Reads `GET /api/panel` from the running `prw serve` on its own thread: the menu-bar icon's look and count and the
    /// panel's state, tiles and switches, or why not.
    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        self.read("/api/panel".into(), "menu-bar panel", PanelAnswer::parse)
    }

    /// Posts a press of the menu-bar panel to the running `prw serve`: the page's own Power on, Shut down, interval or switch.
    fn panel_press(&self, press: PanelPress) -> Receiver<Result<String, String>> {
        let (path, body) = Self::panel_request(press);
        self.post(path, body)
    }

    /// Reads `GET /api/usage` from the running `prw serve` on its own thread: your plan's numbers, what PR Watch used, the
    /// limits and the chart, or why not.
    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        self.read("/api/usage".into(), "Usage", UsageAnswer::parse)
    }

    /// Reads `GET /api/ui` from the running `prw serve` on its own thread: the mode and the theme of each side.
    fn look(&self) -> Receiver<Result<Appearance, String>> {
        self.read("/api/ui".into(), "look", Appearance::parse)
    }

    /// Posts `POST /api/ui`: keeps the mode and the theme of each side, with the rest of the look.
    fn keep_look(&self, look: Appearance) -> Receiver<Result<String, String>> {
        self.post("/api/ui", look.body())
    }

    /// Reads `GET /api/update/line` from the running `prw serve` on its own thread: the line, the Update button or nothing, or why not.
    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        self.read("/api/update/line".into(), "update line", UpdateLine::parse)
    }

    /// Reads `GET /api/merged` from the running `prw serve` on its own thread: the merged PRs of others and yours, narrowed to
    /// `repo` when it is set, or why not.
    fn merged(&self, repo: Option<String>) -> Receiver<Result<MergedAnswer, String>> {
        let path = match repo {
            Some(repo) => format!("/api/merged?repo={}", Query::encoded(&repo)),
            None => "/api/merged".into(),
        };
        self.read(path, "Merged", MergedAnswer::parse)
    }

    /// Posts one of the page's own presses on the Merged lists, on a thread of its own: `prw`'s words, or why it did not do it.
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
        };
        self.post(path, body)
    }

    /// Reads `GET /api/recent` from the running `prw serve` on its own thread: one page of what happened, or why not.
    fn recent(&self, ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        let path = format!("/api/recent?{}", ask.query());
        self.read(path, "Recent", RecentAnswer::parse)
    }

    /// Posts `POST /api/update`: installs the newest release, on a thread of its own (the download takes a while).
    fn update_now(&self) -> Receiver<Result<String, String>> {
        self.post("/api/update", json!({}))
    }

    /// Posts `POST /api/update/check`: looks for a new release now, on a thread of its own. `prw`'s words, or why it did not look.
    fn update_check(&self) -> Receiver<Result<String, String>> {
        self.post("/api/update/check", json!({}))
    }

    /// Reads `GET /api/whatsnew?at=<version>` on a thread of its own: the changelog's notes of that version, or why not.
    fn whats_new(&self, version: String) -> Receiver<Result<WhatsNew, String>> {
        let path = format!("/api/whatsnew?at={}", Query::encoded(&version));
        self.read(path, "What's new", WhatsNew::parse)
    }

    /// Posts a card action to the running `prw serve`: a switch or a press to `POST /api/action`, a
    /// ticket's press (Stop, Start, Resume, ...) to `POST /api/tickets/<act>`.
    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>> {
        let (path, body) = Self::request(action);
        self.post(path, body)
    }

    /// Posts Review now (the page's `review-now`, which Go first sends too) on its own thread: what `prw` says and the busy
    /// question it asks, or why it did not queue the review.
    fn review_now(&self, repo: String, number: u32) -> Receiver<Result<Pressed, String>> {
        self.on_thread(move |state_dir| {
            let body = json!({"action": "review-now", "repo": repo, "pr": number}).to_string();
            match prw_serve::Serve::of(state_dir).post("/api/action", &body) {
                Ok((status, raw)) if Self::accepted(status, &raw).is_some() => Pressed::parse(&raw)
                    .map_err(|err| format!("could not read the Review now answer: {err}")),
                Ok((status, raw)) => Err(Self::refusal(status, &raw)),
                Err(failure) => Err(failure.line),
            }
        })
    }

    /// Reads `GET /api/repos/seen` from the running `prw serve` on its own thread: your GitHub repos, or why not.
    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        self.on_thread(
            |state_dir| match prw_serve::Serve::of(state_dir).get("/api/repos/seen") {
                Ok((200, body)) => SeenRepo::parse(&body).map_err(|err| err.to_string()),
                Ok((status, body)) => Err(Self::why(status, &body)),
                Err(failure) => Err(failure.line),
            },
        )
    }

    /// Posts `POST /api/repos/add`: watch `repo` with the defaults.
    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>> {
        self.post("/api/repos/add", json!({"repo": repo}))
    }

    /// Reads `GET /api/settings` from the running `prw serve` on its own thread: GitHub and Credentials, or why not.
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

    /// Reads `GET /api/settings/fields` from the running `prw serve` on its own thread: the plain settings of the other
    /// sections, or why not.
    fn fields(&self) -> Receiver<Result<Fields, String>> {
        self.read("/api/settings/fields".into(), "Settings", Fields::parse)
    }

    /// Reads `GET /api/settings/fields?find=`: the settings a Search keeps.
    fn fields_found(&self, find: String) -> Receiver<Result<Fields, String>> {
        let path = if find.trim().is_empty() {
            "/api/settings/fields".to_string()
        } else {
            format!("/api/settings/fields?find={}", Query::encoded(find.trim()))
        };
        self.read(path, "Settings", Fields::parse)
    }

    /// Posts `POST /api/settings/set`: saves `key` = `value` (empty clears it to its default).
    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>> {
        self.post("/api/settings/set", json!({"key": key, "value": value}))
    }

    /// Posts `POST /api/settings/github/sign-in`: starts the GitHub device sign-in.
    fn sign_in(&self) -> Receiver<Result<String, String>> {
        self.post("/api/settings/github/sign-in", json!({}))
    }

    /// Posts `POST /api/settings/github/access`: asks GitHub who you are and whether each repo reads.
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

    /// Posts `POST /api/settings/jira/test`: asks Jira who the email and token belong to, without saving.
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

    /// Posts `POST /api/settings/jira/login`: saves the Jira work email and API token.
    fn save_jira_login(&self, email: String, token: String) -> Receiver<Result<String, String>> {
        self.post(
            "/api/settings/jira/login",
            json!({"email": email, "token": token}),
        )
    }

    /// Reads `GET /api/keys` from the running `prw serve` on its own thread: the keys changed from the defaults.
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

    /// Posts `POST /api/keys`: keeps `keys` as the whole set of changed keys.
    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        self.post("/api/keys", json!({"keys": keys}))
    }

    /// Reads `GET /api/welcome` from the running `prw serve` on its own thread: what PR Watch lacks, or why not.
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

    /// Reads your tickets from the running `prw serve` on its own thread, or why not: the kept list is `GET /api/tickets`,
    /// and Jira first is `POST /api/tickets/read` (with `{"now": true}` for the round arrow). The posts answer with the
    /// tab's own JSON and no `ok`, so they are not `Self::post`.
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

    /// Reads `GET /api/errors` from the running `prw serve` on its own thread: every error `prw` kept, or why not.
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

    /// Posts `POST /api/errors/acknowledge`: every open error (`{"all": true}`) or these (`{"ids": [...]}`).
    fn acknowledge_errors(&self, which: Acknowledge) -> Receiver<Result<String, String>> {
        self.post("/api/errors/acknowledge", which.body())
    }

    /// Reads `GET /api/health` from the running `prw serve` on its own thread: the last result, or with `fresh` a new run
    /// (`?fresh=1`) that asks `gh` again. An answer without its checks is a failed read.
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

    /// Reads `GET /api/activity` from the running `prw serve` on its own thread: what PR Watch did under your name, the
    /// page `ask` names, or why not.
    fn activity(&self, ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        let path = format!("/api/activity?{}", ask.query());
        self.read(path, "Activity", ActivityAnswer::parse)
    }

    /// Reads `GET /api/logs` from the running `prw serve` on its own thread: the lines of one log that `ask` names, or
    /// why not.
    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        let path = format!("/api/logs?{}", ask.query());
        self.read(path, "Logs", LogsAnswer::parse)
    }

    /// Reads `GET /api/sessions` from the running `prw serve` on its own thread: one page of the sessions, worded by `prw`,
    /// or why not.
    fn sessions(&self, page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        let path = format!("/api/sessions?page={page}");
        self.read(path, "Sessions", SessionsAnswer::parse)
    }

    /// Reads `GET /api/sessions/screen` from the running `prw serve` on its own thread: the screen of the session `id`, or
    /// why not; a session with no screen answers 404 and its message.
    fn session_screen(&self, id: String) -> Receiver<Result<Screen, String>> {
        let path = format!("/api/sessions/screen?id={}", Query::encoded(&id));
        self.read(path, "session screen", Screen::parse)
    }

    /// Posts `POST /api/sessions/size` to the running `prw serve` on its own thread: sizes the session `id` to `cols` x `rows`
    /// and gives the size it had, or why not.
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

    /// Reads `GET /api/stages`: a ticket's or a story's map for `ticket:KEY`, a teammate's PR you review for
    /// `review:repo#number`, a PR's of yours for `repo#number`.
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

    /// Asks `POST /api/action rebase-now` with `ask`, on a thread of its own: what the rebase would do, read from GitHub
    /// now, which changes nothing. A refusal says why.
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

    /// Reads `GET /api/tickets/comments?key=`: the Jira comments of the ticket, on a thread of its own as Jira is slow.
    fn comments(&self, key: String) -> Receiver<Result<Comments, String>> {
        let path = format!("/api/tickets/comments?key={}", Query::encoded(&key));
        self.read(path, "comments", Comments::parse)
    }

    /// Posts `POST /api/action` with the word of the Logs folder, the Support bundle or one log's file (`reveal-log` with its
    /// name).
    fn reveal(&self, reveal: Reveal) -> Receiver<Result<String, String>> {
        self.post("/api/action", reveal.body())
    }

    /// A GET of a Settings tool on a thread of its own.
    fn tool_read(&self, path: String) -> Receiver<Told> {
        self.on_thread(
            move |state_dir| match prw_serve::Serve::of(state_dir).get(&path) {
                Ok((status, raw)) => Self::told(status, &raw),
                Err(failure) => Told::failed(failure.line),
            },
        )
    }

    /// A POST to a Settings tool on a thread of its own.
    fn tool_post(&self, path: String, body: serde_json::Value) -> Receiver<Told> {
        self.on_thread(move |state_dir| {
            match prw_serve::Serve::of(state_dir).post(&path, &body.to_string()) {
                Ok((status, raw)) => Self::told(status, &raw),
                Err(failure) => Told::failed(failure.line),
            }
        })
    }
}

#[cfg(test)]
#[path = "tests/windowwords.rs"]
mod tests;
