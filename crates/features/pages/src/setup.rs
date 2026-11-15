//! The first run at /setup as HTML and htmx: screen 1 ("Before you start", only when something blocks), screen 2 ("Your
//! repos"), Start watching and its end. Every screen stays on the path /setup (the desktop app tests it); the parts
//! htmx swaps in are the addresses under it.
use prw_core::config::Settings;
use std::collections::BTreeMap;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use axum::extract::{Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_core::{clock, programs};
use prw_firstrun::before::Before;
use prw_firstrun::checkline::CheckLine;
use prw_firstrun::login::DeviceLogin;
use prw_firstrun::repos::{self, Seen, Worked};
use prw_firstrun::reviewskills::ReviewSkills;
use prw_firstrun::start::{Ask, Saved};
use prw_firstrun::team::Team;
use serde_json::{json, Value};

use crate::cards::Cards;
use crate::form::Form;
use crate::look::Pages;
use crate::pressed::Pressed;
use crate::tickets::Tickets;
use crate::{Error, Handed};

const SCRIPT: &str = concat!(
    include_str!("../static/pick.js"),
    include_str!("../static/setup.js")
);
/// What a run again opens in Settings, in the order of the end screen: the section and what it is for.
const LATER: [(&str, &str, &str); 4] = [
    (
        "jira",
        "Jira",
        "Claude reads the ticket behind a PR, and My tickets lists yours.",
    ),
    (
        "usage",
        "Your plan's usage",
        "See it, and cap what PR Watch may use of it.",
    ),
    (
        "claude",
        "Claude Code",
        "The ticket board, and waiting PRs when you open Claude.",
    ),
    ("updates", "Updates", "That install by themselves."),
];

/// The first check: the check loop checks once, waits for it, and answers `{ok, message, steps}`.
pub type FirstCheck = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = Value> + Send>> + Send + Sync>;

/// Uninstall, as the Settings button asks it: `true` keeps your settings; answers `{lines, left}` and then the server stops.
pub type Uninstall =
    Arc<dyn Fn(bool) -> Pin<Box<dyn Future<Output = Result<Value, Handed>> + Send>> + Send + Sync>;

/// What Phone shows: `{on, status, url, network, lines [{text, level}], qr}`.
pub type PhoneState = Arc<dyn Fn() -> Value + Send + Sync>;

/// Phone switched on or off; answers the server's `(status code, {ok, message, phone})`.
pub type PhoneSwitch =
    Arc<dyn Fn(bool) -> Pin<Box<dyn Future<Output = (u16, Value)> + Send>> + Send + Sync>;

/// The whole status as the page reads it (`/api/status`, without `update`). It reads the db: call it off the async thread.
pub type Status = Arc<dyn Fn() -> Result<Value, Handed> + Send + Sync>;

/// What the first run, Settings and the cards need from the server around them.
#[derive(Clone)]
pub struct Setup {
    pub first_check: FirstCheck,
    pub status: Status,
    pub uninstall: Uninstall,
    pub phone_state: PhoneState,
    pub phone_switch: PhoneSwitch,
    pub tickets: Tickets,
    pub cards: Cards,
    /// `default-presets.json` of the install.
    pub presets: PathBuf,
    /// `support.json` of the install: the coffee line.
    pub support: PathBuf,
    /// Where the docs are read, no trailing slash (a "?" tooltip's More link); empty: no More link.
    pub docs: String,
}

#[derive(Clone)]
struct Run {
    pages: Pages,
    setup: Setup,
    login: Arc<Mutex<Option<DeviceLogin>>>,
    pressed: Arc<Mutex<Pressed>>,
}

impl Run {
    /// How often the team preset picked on screen 2 checks, in seconds; none without a preset or its interval.
    fn preset_interval(&self, fields: &Form) -> Option<u64> {
        fields
            .first("preset")
            .and_then(|title| Team::new(&self.pages.state_dir, &self.setup.presets).find(title))
            .and_then(|preset| preset["check_interval"].as_u64())
    }

    /// Several parts in one answer: htmx swaps the first into its target and the others by their own ids.
    fn joined(&self, names: &[&str], context: &Value) -> Response {
        let parts: Result<Vec<String>, Error> = names
            .iter()
            .map(|name| self.pages.render(name, context))
            .collect();
        match parts {
            Ok(parts) => (
                [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
                parts.concat(),
            )
                .into_response(),
            Err(said) => (StatusCode::INTERNAL_SERVER_ERROR, said.to_string()).into_response(),
        }
    }

    /// A host as typed: letters, digits, dots, dashes and a port; else github.com.
    fn host_of(&self, given: Option<&str>) -> String {
        let fits = |host: &str| {
            !host.is_empty()
                && host.len() <= 100
                && host
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b))
        };
        if let Some(host) = given.filter(|host| fits(host)) {
            return host.to_string();
        }
        Settings::of(&self.pages.state_dir)
            .setting("github_host")
            .as_str()
            .filter(|host| fits(host))
            .unwrap_or("github.com")
            .to_string()
    }

    fn title(&self) -> String {
        Settings::of(&self.pages.state_dir)
            .setting("title")
            .as_str()
            .filter(|title| !title.is_empty())
            .unwrap_or("PR Watch")
            .to_string()
    }

    /// Screen 1's data: what blocks, the sign-in under way on this host, and the rows' last problems and busy words.
    fn before_context(&self, host: &str) -> Value {
        let data = Before::read(&self.pages.state_dir, host);
        let login = lock(&self.login)
            .as_ref()
            .filter(|login| login.host() == host)
            .map(DeviceLogin::state);
        let keys: Vec<&str> = data["rows"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter_map(|row| row["key"].as_str())
            .collect();
        let pressed = lock(&self.pressed).shown(&keys);
        json!({
            "before": data, "login": login,
            "busy": pressed["busy"], "problems": pressed["problems"],
        })
    }

    /// The line under Start watching: "3 repos · checks every 1 min · notifications on · …".
    fn summary_context(&self, count: usize, interval: Option<u64>) -> Value {
        let settings = Settings::of(&self.pages.state_dir);
        let seconds = interval
            .or_else(|| settings.setting("check_interval").as_u64())
            .unwrap_or(60);
        json!({
            "count": format!("{count} repo{}", if count == 1 { "" } else { "s" }),
            "checks": checks(seconds), "notifications": settings.notifications_on(),
        })
    }

    /// Screen 2's data. A self again starts from the saved repos and the saved switch; a first self from where you worked.
    fn repos_context(&self, host: &str, chosen: Choice) -> Value {
        let state_dir = &self.pages.state_dir;
        let found = look(host);
        let saved = Saved::of(state_dir);
        let claude = programs::find("claude").is_some();
        let worked: &[Worked] = found.worked.as_deref().unwrap_or_default();
        let seen: &[Seen] = found.seen.as_ref().map_or(&[], |list| list.as_slice());
        let ticked = chosen.ticked.clone().unwrap_or_else(|| match &saved {
            Some(saved) => saved.repos.clone(),
            None => worked.iter().map(|work| work.repo.clone()).collect(),
        });
        let private = |repo: &str| seen.iter().any(|one| one.repo == repo && one.private);
        let mut names: Vec<(String, String)> = worked
            .iter()
            .map(|work| (work.repo.clone(), work.why()))
            .collect();
        for repo in &ticked {
            if !names.iter().any(|(name, _)| name == repo) {
                names.push((repo.clone(), String::new()));
            }
        }
        let rows: Vec<Value> = names
            .iter()
            .map(|(repo, why)| row(repo, ticked.contains(repo), private(repo), why, true))
            .collect();
        let empty_note = match &found.worked {
            Err(why) => format!("Your PRs could not be read ({why}). Search your repos."),
            Ok(_) => "No PR of yours in the last 90 days, so nothing is ticked. Search your repos."
                .into(),
        };
        let review = claude
            && chosen
                .review
                .or_else(|| saved.as_ref().and_then(|saved| saved.review))
                .unwrap_or(true);
        let interval = chosen
            .preset
            .as_deref()
            .and_then(|title| Team::new(state_dir, &self.setup.presets).find(title))
            .and_then(|preset| preset["check_interval"].as_u64());
        let mut context = self.summary_context(ticked.len(), interval);
        context["host"] = json!(host);
        context["login"] = json!(found.login.as_deref().unwrap_or_default());
        context["change"] = json!(false);
        context["refused"] = Value::Null;
        context["rows"] = json!(rows);
        context["empty_note"] = json!(empty_note);
        context["total"] = json!(seen.len());
        context["presets"] = json!(Team::new(state_dir, &self.setup.presets).titles());
        context["preset"] = json!(chosen.preset.unwrap_or_default());
        context["claude"] = json!(claude);
        context["review"] = json!(review);
        context["problem"] = json!(chosen.problem);
        context
    }

    /// The screen a visit opens: screen 1 when something blocks, else screen 2.
    fn screen(&self, host: &str, chosen: Choice) -> (&'static str, Value) {
        let first = self.before_context(host);
        if first["before"]["blocked"] == json!(true) {
            ("setup_before.html", first)
        } else {
            ("setup_repos.html", self.repos_context(host, chosen))
        }
    }

    fn support(&self) -> Value {
        std::fs::read_to_string(&self.setup.support)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null)
    }
    /// A screen that says what stopped, with Back.
    fn failed(
        &self,
        title: &str,
        done: &[String],
        problems: &[String],
        form: &Form,
        host: &str,
    ) -> Response {
        self.pages.html(
            "setup_failed.html",
            json!({
                "title": title, "done": done, "problems": problems, "host": host,
                "repos": form.all("repo"), "review": form.first("review").is_some(),
                "preset": form.first("preset").unwrap_or_default(),
            }),
        )
    }
}

fn lock<T>(held: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

fn broken() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "The setup stopped: see the logs.",
    )
        .into_response()
}

pub fn routes<S: Clone + Send + Sync + 'static>(pages: Pages, setup: Setup) -> Router<S> {
    let run = Run {
        pages,
        setup,
        login: Arc::default(),
        pressed: Arc::default(),
    };
    Router::new()
        .route("/setup", get(index))
        .route("/setup/page.js", get(script))
        .route("/setup/before", get(before_part))
        .route("/setup/login", post(sign_in))
        .route("/setup/fix", post(fix))
        .route("/setup/repos", get(repos_part))
        .route("/setup/back", post(back))
        .route("/setup/change", get(change))
        .route("/setup/signed", post(signed))
        .route("/setup/team", post(use_team))
        .route("/setup/search", get(search))
        .route("/setup/add", post(add))
        .route("/setup/summary", post(summary))
        .route("/setup/start", post(start_watching))
        .with_state(run)
}

/// How the checks run, for the line under Start watching: "checks every 1 min", or by hand.
fn checks(seconds: u64) -> String {
    match seconds {
        0 => "checks by hand (Manual)".into(),
        n if n % 3600 == 0 => format!("checks every {} h", n / 3600),
        n if n % 60 == 0 => format!("checks every {} min", n / 60),
        n => format!("checks every {n} s"),
    }
}

/// What the page is told about screen 2's choices: the ticks, the switch and a team preset used.
#[derive(Default)]
struct Choice {
    ticked: Option<Vec<String>>,
    review: Option<bool>,
    preset: Option<String>,
    problem: Option<String>,
}

fn choice(fields: &Form) -> Choice {
    Choice {
        ticked: Some(fields.all("repo")),
        review: Some(fields.first("review").is_some()),
        preset: fields.first("preset").map(String::from),
        problem: None,
    }
}

struct Looked {
    login: Result<String, Error>,
    worked: Result<Vec<Worked>, Error>,
    seen: Result<Arc<Vec<Seen>>, Error>,
}

/// The three things screen 2 asks gh, at once.
fn look(host: &str) -> Looked {
    let now = clock::now();
    std::thread::scope(|scope| {
        let worked = scope.spawn(|| Worked::of_host(host, now).map_err(Error::from));
        let seen = scope.spawn(|| Seen::kept(host).map_err(Error::from));
        Looked {
            login: repos::login(host).map_err(Error::from),
            worked: worked.join().unwrap_or(Err(Error::GhStopped)),
            seen: seen.join().unwrap_or(Err(Error::GhStopped)),
        }
    })
}

fn row(repo: &str, ticked: bool, private: bool, why: &str, shown: bool) -> Value {
    json!({"repo": repo, "ticked": ticked, "private": private, "why": why, "shown": shown})
}

/// A screen or a part of one, built where gh may be asked, then rendered.
async fn shown(
    run: Run,
    template: &'static str,
    make: impl FnOnce(&Run) -> Value + Send + 'static,
) -> Response {
    let again = run.clone();
    match blocking(move || make(&again)).await {
        Some(context) => run.pages.html(template, context),
        None => broken(),
    }
}

async fn index(State(run): State<Run>, Query(query): Query<Form>) -> Response {
    let host = run.host_of(query.first("host"));
    let again = run.clone();
    let Some((name, mut page)) = blocking(move || again.screen(&host, Choice::default())).await
    else {
        return broken();
    };
    page["screen"] = json!(name);
    page["title"] = json!(run.title());
    page["rerun"] = json!(run.pages.state_dir.config().is_file());
    run.pages.html("setup.html", page)
}

async fn script() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        SCRIPT,
    )
        .into_response()
}

/// Screen 1 as a part: what the polling and the sign-in and the fixes of screen 1 swap in, also when nothing blocks
/// any more (the row is green and Continue goes on).
async fn before_screen(run: Run, host: String) -> Response {
    shown(run, "setup_before.html", move |run| {
        run.before_context(&host)
    })
    .await
}

async fn before_part(State(run): State<Run>, Query(query): Query<Form>) -> Response {
    let host = run.host_of(query.first("host"));
    before_screen(run, host).await
}

async fn sign_in(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    lock(&run.pressed).began("login");
    let problem = match DeviceLogin::start(&host) {
        Ok(login) => {
            *lock(&run.login) = Some(login);
            None
        }
        Err(why) => Some(why.to_string()),
    };
    lock(&run.pressed).ended("login", problem);
    before_screen(run, host).await
}

/// A fix: the system's installer for a missing tool. From screen 2 (the Claude Code button) the ticks stay.
async fn fix(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    let tool = form.first("tool").unwrap_or_default().to_string();
    if !["git", "gh", "claude", "docker"]
        .iter()
        .any(|one| *one == tool)
    {
        return (StatusCode::BAD_REQUEST, "No such tool.").into_response();
    }
    let asked = tool.clone();
    let pressed = run.pressed.clone();
    // Busy from the press on, not from the installer's start, so a redraw that follows shows it. The end sits inside
    // the closure: it runs to the end even when the request is dropped meanwhile.
    lock(&pressed).began(&tool);
    let problem = blocking(move || {
        let problem = prw_install::Install::fix(&asked)
            .err()
            .map(|why| why.to_string());
        lock(&pressed).ended(&asked, problem.clone());
        problem
    })
    .await
    .flatten();
    if form.first("screen") == Some("repos") {
        let mut chosen = choice(&form);
        chosen.problem = problem;
        return shown(run, "setup_repos.html", move |run| {
            run.repos_context(&host, chosen)
        })
        .await;
    }
    before_screen(run, host).await
}

async fn repos_part(State(run): State<Run>, Query(query): Query<Form>) -> Response {
    let host = run.host_of(query.first("host"));
    shown(run, "setup_repos.html", move |run| {
        run.repos_context(&host, Choice::default())
    })
    .await
}

/// Back from a failed start: screen 2 with the ticks, the switch and the team as they were.
async fn back(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    shown(run, "setup_repos.html", move |run| {
        run.repos_context(&host, choice(&form))
    })
    .await
}

async fn change(State(run): State<Run>, Query(query): Query<Form>) -> Response {
    let host = run.host_of(query.first("host"));
    shown(run, "setup_signed.html", move |_| {
        signed_context(&host, None)
    })
    .await
}

/// The signed-in line with its fields open: the host and the login to use.
fn signed_context(host: &str, refused: Option<String>) -> Value {
    json!({"change": true, "host": host, "login": repos::login(host).unwrap_or_default(), "refused": refused})
}

/// Change's Use: another host, or a login; a login other than gh's is refused.
async fn signed(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    let wanted = form.first("login").map(String::from);
    let again = host.clone();
    let gh_login = blocking(move || repos::login(&again)).await;
    if let Some(Ok(login)) = &gh_login {
        if wanted.as_ref().is_some_and(|wanted| wanted != login) {
            let said = format!(
                "gh is logged in as {login}, not {}",
                wanted.unwrap_or_default()
            );
            return run
                .pages
                .html("setup_signed.html", signed_context(&host, Some(said)));
        }
    }
    let again = run.clone();
    let found = blocking(move || again.screen(&host, Choice::default())).await;
    let Some((name, context)) = found else {
        return broken();
    };
    let mut response = run.pages.html(name, context);
    response
        .headers_mut()
        .insert("HX-Retarget", "#screen".parse().expect("a header value"));
    response
}

/// Use it: the team's repos ticked beside yours, and the line under Start watching with its interval.
async fn use_team(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    let Some(title) = form.first("team").map(String::from) else {
        return (StatusCode::BAD_REQUEST, "Which team?").into_response();
    };
    let again = run.clone();
    let found = blocking(move || {
        let preset = Team::new(&again.pages.state_dir, &again.setup.presets).find(&title)?;
        let mut ticked = form.all("repo");
        for repo in Team::repos(&preset) {
            if !ticked.contains(&repo) {
                ticked.push(repo);
            }
        }
        let chosen = Choice {
            ticked: Some(ticked),
            review: Some(form.first("review").is_some()),
            preset: Some(title),
            problem: None,
        };
        Some(again.repos_context(&host, chosen))
    })
    .await
    .flatten();
    let Some(context) = found else {
        return (StatusCode::NOT_FOUND, "No such team.").into_response();
    };
    run.joined(&["setup_picklist.html", "setup_note.html"], &context)
}

/// The search: every repo you can see that has the words in its name, by owner. What was ticked from an earlier search
/// stays, at the top. Words that match no repo are said back (`missed`), with how to add the repo.
async fn search(State(run): State<Run>, Query(query): Query<Form>) -> Response {
    let host = run.host_of(query.first("host"));
    let typed = query.first("q").unwrap_or_default().trim().to_string();
    let words = typed.to_lowercase();
    let (ticked, listed) = (query.all("repo"), query.all("shown"));
    let found = blocking(move || Seen::kept(&host)).await;
    let Some(found) = found else {
        return broken();
    };
    let mut context = json!({"groups": [], "error": null, "missed": null});
    match found {
        Err(why) => context["error"] = json!(why.to_string()),
        Ok(list) => {
            let mut groups: BTreeMap<String, Vec<Value>> = BTreeMap::new();
            let matching = list
                .iter()
                .filter(|one| !words.is_empty() && one.repo.to_lowercase().contains(&words))
                .take(200);
            let mut placed: Vec<&str> = Vec::new();
            for one in matching {
                let owner = one.repo.split('/').next().unwrap_or_default().to_string();
                groups.entry(owner).or_default().push(row(
                    &one.repo,
                    ticked.contains(&one.repo),
                    one.private,
                    "",
                    false,
                ));
                placed.push(&one.repo);
            }
            if placed.is_empty() && !typed.is_empty() {
                context["missed"] = json!(typed);
            }
            let kept: Vec<Value> = ticked
                .iter()
                .filter(|repo| !listed.contains(repo) && !placed.iter().any(|one| *one == *repo))
                .map(|repo| row(repo, true, false, "", false))
                .collect();
            let mut shown: Vec<Value> = Vec::new();
            if !kept.is_empty() {
                shown.push(json!({"owner": "Ticked", "rows": kept}));
            }
            shown.extend(
                groups
                    .into_iter()
                    .map(|(owner, rows)| json!({"owner": owner, "rows": rows})),
            );
            context["groups"] = json!(shown);
        }
    }
    run.pages.html("setup_found.html", context)
}

/// Add: a repo by name, when gh can read it, ticked at the end of the list and counted in the line under Start
/// watching; else gh's reason. A repo the list already holds is refused before gh is asked.
async fn add(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    let repo = form.first("add").unwrap_or_default().trim().to_string();
    let fits = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    let named = repo
        .split_once('/')
        .is_some_and(|(owner, name)| fits(owner) && fits(name));
    let listed = [form.all("shown"), form.all("repo")]
        .concat()
        .iter()
        .any(|held| held.eq_ignore_ascii_case(&repo));
    let asked = repo.clone();
    let why = if !named {
        Some("Name it as owner/name.".to_string())
    } else if listed {
        Some(format!("{repo} is already in the list above."))
    } else {
        blocking(move || repos::unreadable(&host, &asked))
            .await
            .flatten()
    };
    if let Some(why) = why {
        return run.pages.html(
            "setup_added.html",
            json!({"error": why, "row": Value::Null}),
        );
    }
    let mut context = run.summary_context(form.all("repo").len() + 1, run.preset_interval(&form));
    context["error"] = Value::Null;
    context["row"] = row(&repo, true, false, "", true);
    run.joined(&["setup_added.html", "setup_note.html"], &context)
}

async fn summary(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    run.pages.html(
        "setup_summary.html",
        run.summary_context(form.all("repo").len(), run.preset_interval(&form)),
    )
}

/// Start watching: config.json, the review skills when Automatic review is on, the first check, and the end.
async fn start_watching(State(run): State<Run>, Posted(form): Posted<Form>) -> Response {
    let host = run.host_of(form.first("host"));
    let repos = form.all("repo");
    if repos.is_empty() {
        return run.failed(
            "Nothing was saved",
            &[],
            &["Tick at least one repo.".into()],
            &form,
            &host,
        );
    }
    let review = form.first("review").is_some();
    let again = run.clone();
    let (asked_host, asked_repos, title) = (
        host.clone(),
        repos.clone(),
        form.first("preset").map(String::from),
    );
    let saved = blocking(move || {
        let preset = title
            .and_then(|title| Team::new(&again.pages.state_dir, &again.setup.presets).find(&title));
        let ask = Ask {
            host: &asked_host,
            repos: &asked_repos,
            review,
            preset: preset.as_ref(),
        };
        ask.save_config(&again.pages.state_dir)
    })
    .await;
    let mut done = match saved {
        Some(Ok(lines)) => lines,
        Some(Err(problems)) => {
            return run.failed("Nothing was saved", &[], &problems, &form, &host)
        }
        None => return broken(),
    };
    done.push("The watcher started".into());
    if review {
        let dir = run.pages.state_dir.clone();
        match blocking(move || ReviewSkills { state_dir: &dir }.install()).await {
            Some(Ok(line)) => done.push(line),
            Some(Err(why)) => {
                return run.failed(
                    "Saved, but the skills were not installed",
                    &done,
                    &[why.to_string()],
                    &form,
                    &host,
                )
            }
            None => return broken(),
        }
    }
    let checked = (run.setup.first_check)().await;
    let line = CheckLine {
        steps: &checked["steps"],
        said: checked["message"].as_str().unwrap_or_default(),
    };
    match line.result() {
        Ok(line) => done.push(line),
        Err(why) => {
            return run.failed(
                "Saved, but the first check failed",
                &done,
                &[why.to_string()],
                &form,
                &host,
            )
        }
    }
    let later: Vec<Value> = LATER
        .iter()
        .map(|(section, name, what)| json!({"section": section, "name": name, "what": what}))
        .collect();
    run.pages.html(
        "setup_end.html",
        json!({"repos": repos.len(), "done": done, "later": later, "support": run.support()}),
    )
}
