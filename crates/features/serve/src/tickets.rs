use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use prw_core::action::{TicketButton, TicketWord};
use prw_core::branches::Branches;
use prw_core::claudecli::ClaudeCli;
use prw_core::clock;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::notify::HostNotifier;
use prw_core::power::Power;
use prw_core::programs::HostPrograms;
use prw_core::prreads::PrReads;
use prw_core::session::sessionhost::SessionHost;
use serde_json::{json, Value};

use crate::app::{App, Shared};

type Ask = Query<HashMap<String, String>>;

pub struct TicketRoutes;

impl TicketRoutes {
    pub fn routes() -> Router<App> {
        Router::new()
            .route(
                "/api/tickets",
                get(|app: State<App>| app.0.work(|s| (200, Self::tab(s, None)))),
            )
            .route(
                "/api/tickets/read",
                post(|app: State<App>, body: Option<Json<Value>>| {
                    let now = body.is_some_and(|Json(body)| body["now"] == true);
                    app.0.work(move |s| (200, Self::tab(s, Some(now))))
                }),
            )
            .route("/api/tickets/groups", get(Self::groups))
            .route("/api/tickets/comments", get(Self::comments))
            .route(
                "/api/tickets/jiramoves",
                get(|app: State<App>| app.0.work(|s| (200, Self::moves(s, false)))),
            )
            .route(
                "/api/tickets/jiramoves/read",
                post(|app: State<App>| app.0.work(|s| (200, Self::moves(s, true)))),
            )
            .route(
                "/api/tickets/jiramove",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::JiraMove, app, request)
                }),
            )
            .route(
                "/api/tickets/build",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Build, app, request)
                }),
            )
            .route(
                "/api/tickets/start",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Start, app, request)
                }),
            )
            .route(
                "/api/tickets/mine",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Mine, app, request)
                }),
            )
            .route(
                "/api/tickets/stop",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Stop, app, request)
                }),
            )
            .route(
                "/api/tickets/unclaim",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Unclaim, app, request)
                }),
            )
            .route(
                "/api/tickets/resume",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Resume, app, request)
                }),
            )
            .route(
                "/api/tickets/answer",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Answer, app, request)
                }),
            )
            .route(
                "/api/tickets/mark",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Mark, app, request)
                }),
            )
            .route(
                "/api/tickets/comment-seen",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::CommentSeen, app, request)
                }),
            )
            .route(
                "/api/tickets/auto",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Auto, app, request)
                }),
            )
            .route(
                "/api/tickets/choose",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Choose, app, request)
                }),
            )
            .route(
                "/api/tickets/question",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Question, app, request)
                }),
            )
            .route(
                "/api/tickets/decision",
                post(|app: State<App>, Json(request): Json<Value>| {
                    Self::press(TicketWord::Decision, app, request)
                }),
            )
    }

    fn tab(shared: &Shared, read: Option<bool>) -> Value {
        if let Some(at_once) = read {
            let jira = Jira::open(&shared.state_dir);
            let jira = jira.as_ref().map(|jira| jira as &dyn JiraRest);
            let sessions = SessionHost::new(&shared.state_dir);
            shared.with_db(|conn| {
                let check = prw_tickets::Check {
                    state_dir: &shared.state_dir,
                    sessions: &sessions,
                    programs: &HostPrograms,
                    claude: &ClaudeCli,
                    notifier: &HostNotifier,
                    git: None,
                    branches: None,
                    reads: None,
                    now: clock::now(),
                };
                if at_once {
                    check.read_now(conn, jira);
                } else {
                    check.opened(conn, jira);
                }
            });
        }
        match shared.reader() {
            Ok(conn) => {
                let mut answer = prw_tickets::Tab::answer(&shared.state_dir, &conn);
                answer["checking"] = json!(Power::of(&shared.state_dir).checking(clock::now()));
                answer
            }
            Err(why) => json!({"ok": false, "message": why.to_string()}),
        }
    }

    fn moves(shared: &Shared, fresh: bool) -> Value {
        let jira = Jira::open(&shared.state_dir).ok();
        let jira = jira.as_ref().map(|jira| jira as &dyn JiraRest);
        shared.with_db(|conn| {
            prw_tickets::Statuses {
                state_dir: &shared.state_dir,
                jira,
            }
            .shown(conn, fresh)
        })
    }

    async fn groups(app: State<App>, Query(ask): Ask) -> Response {
        let keys = ask.get("keys").cloned().unwrap_or_default();
        app.0
            .work(move |shared| match shared.reader() {
                Ok(conn) => {
                    let asked: Vec<&str> = keys
                        .split(',')
                        .map(str::trim)
                        .filter(|key| !key.is_empty())
                        .collect();
                    (
                        200,
                        prw_tickets::Tab::groups_of(&shared.state_dir, &conn, &asked),
                    )
                }
                Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
            })
            .await
    }

    async fn comments(app: State<App>, Query(ask): Ask) -> Response {
        let key = ask.get("key").cloned().unwrap_or_default();
        app.0
            .work(move |shared| match shared.reader() {
                Ok(conn) => {
                    let jira = Jira::open(&shared.state_dir).ok();
                    prw_tickets::Comments {
                        key: &key,
                        jira: jira.as_ref().map(|jira| jira as &dyn JiraRest),
                    }
                    .listed(&conn)
                }
                Err(why) => (500, json!({"ok": false, "message": why.to_string()})),
            })
            .await
    }

    async fn press(word: TicketWord, app: State<App>, request: Value) -> Response {
        app.0
            .work(move |shared| {
                let button = TicketButton::parse(word, &request);
                let key = button.key();
                let jira = Jira::open(&shared.state_dir);
                let jira = jira.as_ref().map(|jira| jira as &dyn JiraRest);
                let sessions = SessionHost::new(&shared.state_dir);
                let git = GitCli::find().ok();
                let github = Github::find().ok();
                let outcome = shared.with_db(|conn| {
                    prw_tickets::Press {
                        state_dir: &shared.state_dir,
                        sessions: &sessions,
                        programs: &HostPrograms,
                        claude: &ClaudeCli,
                        notifier: &HostNotifier,
                        git: git.as_ref().map(|git| git as &dyn Git),
                        branches: github.as_ref().map(|gh| gh as &dyn Branches),
                        reads: github.as_ref().map(|gh| gh as &dyn PrReads),
                        reg: &shared.registry,
                        now: clock::now(),
                    }
                    .run(conn, jira, button, &request["version"])
                });
                let mut said = json!({"ok": outcome.is_ok(), "answer": Self::tab(shared, None)});
                let line = outcome
                    .as_ref()
                    .map_or_else(ToString::to_string, Clone::clone);
                if outcome.is_err() {
                    prw_core::log::action(&format!(
                        "tickets: {key} {} refused: {line}",
                        word.as_str()
                    ));
                }
                if !line.is_empty() {
                    said["message"] = json!(line);
                }
                let code = match outcome {
                    Ok(_) => 200,
                    Err(prw_tickets::Error::Stale) => 409,
                    Err(_) => 400,
                };
                (code, said)
            })
            .await
    }
}
