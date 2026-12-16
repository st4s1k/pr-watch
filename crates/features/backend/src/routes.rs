use std::collections::HashMap;
use std::sync::Arc;

use prw_cards::{Part, Which};
use prw_store::keep;
use prw_store::registry::Registry;
use prw_store::store::{Db, Store};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::accountspress::AccountRoutes;
use crate::action::Buttons;
use crate::cards::CardRoutes;
use crate::chatroutes::ChatRoutes;
use crate::exportpress::ExportPress;
use crate::fixpress::FixPress;
use crate::installpress::InstallPress;
use crate::instructroutes::InstructRoutes;
use crate::keyspress::KeyRoutes;
use crate::mergepress::MergePress;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::repospress::RepoRoutes;
use crate::runs::RunPicker;
use crate::runtime::AppRuntime;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;
use crate::tickets::TicketRoutes;
use crate::toolspress::ToolRoutes;
use crate::updatepress::UpdatePress;
use crate::usagepress::UsagePress;
use crate::welcomepress::WelcomeRoutes;

type Keep = (&'static str, fn(&str) -> bool);
type PostHandler = fn(&Arc<AppRuntime>, &Value) -> (u16, Value);

fn theme_id(v: &str) -> bool {
    (1..=24).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase())
}

const LOOK: [Keep; 7] = [
    ("theme", theme_id),
    ("motion", |v| v == "reduce" || v == "full"),
    ("mode", |v| ["dark", "light", "system"].contains(&v)),
    ("darkTheme", theme_id),
    ("lightTheme", theme_id),
    ("sideWidth", |v| {
        (1..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit())
    }),
    ("whatsNewSeen", |v| {
        (1..=40).contains(&v.len())
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
    }),
];

pub struct Backend;

impl Backend {
    pub fn split_path(path: &str) -> (&str, HashMap<String, String>) {
        match path.split_once('?') {
            Some((route, query)) => (route, Self::parse_query(query)),
            None => (path, HashMap::new()),
        }
    }

    fn parse_query(query: &str) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_k, raw_v) = pair.split_once('=').unwrap_or((pair, ""));
            out.insert(Self::decode(raw_k), Self::decode(raw_v));
        }
        out
    }

    fn decode(raw: &str) -> String {
        let bytes = raw.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'+' => {
                    out.push(b' ');
                    i += 1;
                }
                b'%' if i + 2 < bytes.len() => {
                    let hi = (bytes[i + 1] as char).to_digit(16);
                    let lo = (bytes[i + 2] as char).to_digit(16);
                    if let (Some(h), Some(l)) = (hi, lo) {
                        if let Ok(byte) = u8::try_from(h * 16 + l) {
                            out.push(byte);
                            i += 3;
                            continue;
                        }
                    }
                    out.push(b'%');
                    i += 1;
                }
                byte => {
                    out.push(byte);
                    i += 1;
                }
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    pub fn get(runtime: &AppRuntime, path: &str) -> (u16, Value) {
        let (route, ask) = Self::split_path(path);
        Self::get_inner(
            &runtime.state_dir,
            &*runtime.parts,
            &runtime.registry,
            Some(runtime),
            route,
            &ask,
        )
    }

    pub fn post(runtime: &Arc<AppRuntime>, path: &str, body: &Value) -> (u16, Value) {
        let rt = Arc::clone(runtime);
        let owned_path = path.to_string();
        let owned_body = body.clone();
        runtime
            .tokio
            .block_on(Self::post_async(&rt, &owned_path, &owned_body))
    }

    pub async fn get_async(runtime: &Arc<AppRuntime>, path: &str) -> (u16, Value) {
        let rt = Arc::clone(runtime);
        let owned = path.to_string();
        tokio::task::spawn_blocking(move || Self::get(&rt, &owned))
            .await
            .unwrap_or_else(|_| (500, json!({"ok": false, "message": "the read broke"})))
    }

    pub async fn post_async(
        runtime: &Arc<AppRuntime>,
        path: &str,
        request: &Value,
    ) -> (u16, Value) {
        let (route, _) = Self::split_path(path);
        let answer = match route {
            "/api/action" => Buttons::action(runtime, request).await,
            "/api/setup/uninstall" => InstallPress::uninstall(Arc::clone(runtime), request).await,
            _ => {
                let rt = Arc::clone(runtime);
                let owned_route = route.to_string();
                let body = request.clone();
                tokio::task::spawn_blocking(move || Self::post_sync(&rt, &owned_route, &body))
                    .await
                    .unwrap_or_else(|_| (500, json!({"ok": false, "message": "the press broke"})))
            }
        };
        if answer.0 < 400 {
            runtime.nudge();
        }
        answer
    }

    pub(crate) fn get_inner(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
        route: &str,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        match route {
            "/api/ui" => Self::read_look(state_dir),
            "/api/status" => match runtime {
                Some(rt) => CardRoutes::status(rt),
                None => CardRoutes::read_state(state_dir, registry, parts, None).map_or_else(
                    |why| (500, json!({"error": "failed", "message": why.to_string()})),
                    |(_, state)| (200, state),
                ),
            },
            "/api/summary" => CardRoutes::summary(state_dir, registry, parts),
            "/api/my-prs" => CardRoutes::my_prs(state_dir, registry, parts, runtime),
            "/api/reviews" => CardRoutes::reviews(state_dir, registry, parts, runtime),
            "/api/queue" => CardRoutes::queue(state_dir, registry, parts, runtime),
            "/api/panel" => CardRoutes::panel(state_dir, registry, parts, runtime),
            "/api/merged" => CardRoutes::merged(state_dir, registry, parts, runtime, ask),
            "/api/history" => CardRoutes::history(state_dir, registry, parts, runtime, ask),
            "/api/recent" => CardRoutes::recent(state_dir, registry, parts, runtime, ask),
            "/api/map" => CardRoutes::map(state_dir, registry, ask, Which::Pr),
            "/api/stages" => CardRoutes::stages(state_dir, registry, ask),
            "/api/map/review" => CardRoutes::reviewed(state_dir, registry, ask),
            "/api/map/diagram" => CardRoutes::parted(registry, ask),
            "/api/map/review/diagram" => CardRoutes::picture(registry, Some(Part::Review)),
            "/api/check-steps" => Buttons::steps(state_dir),
            "/api/settings" => {
                AccountRoutes::settings(state_dir, parts, runtime.map(|r| &r.sign_in))
            }
            "/api/settings/fields" => AccountRoutes::fields(state_dir, parts, ask),
            "/api/settings/repos" => ToolRoutes::repos(state_dir, parts),
            "/api/settings/ai-provider" => ToolRoutes::claude(state_dir),
            "/api/settings/ai-provider/how" => ToolRoutes::how(state_dir, ask),
            "/api/settings/undo" => ToolRoutes::undo(state_dir, parts),
            "/api/tickets" => TicketRoutes::tab(state_dir, parts),
            "/api/tickets/groups" => TicketRoutes::groups(state_dir, parts, ask),
            "/api/tickets/comments" => TicketRoutes::comments(state_dir, parts, ask),
            "/api/tickets/jiramoves" => match runtime {
                Some(rt) => TicketRoutes::moves(rt, false),
                None => TicketRoutes::moves_read_only(state_dir),
            },
            "/api/tickets/instructions" => InstructRoutes::list(state_dir),
            "/api/tickets/draft" => InstructRoutes::draft(state_dir, ask),
            "/api/newticket/draft" => ChatRoutes::draft(state_dir, parts, ask),
            "/api/newticket/needed" => ChatRoutes::needed(state_dir, parts),
            "/api/chat" => ChatRoutes::read(state_dir, parts, ask),
            "/api/ticketchat" => ChatRoutes::ticket_chats(state_dir, parts, ask),
            "/api/errors" => Reports::errors(state_dir),
            "/api/health" => Reports::health(state_dir, registry, parts, ask),
            "/api/activity" => Reports::activity(state_dir, ask),
            "/api/logs" => Reports::logs_sheet(state_dir, ask),
            "/api/runs" => RunPicker::answer(state_dir, ask),
            "/api/did" => RunPicker::did(state_dir, ask),
            "/api/sessions" => SessionRoutes::list(state_dir, parts, ask),
            "/api/sessions/screen" => SessionRoutes::screen(state_dir, parts, ask),
            "/api/config" => SettingsPress::config(state_dir, parts),
            "/api/config/undo" => SettingsPress::undo_preview(state_dir, parts),
            "/api/presets" => SettingsPress::presets_list(state_dir),
            "/api/refs" => SettingsPress::refs_list(state_dir),
            "/api/keys" => KeyRoutes::read(state_dir),
            "/api/repos/seen" => RepoRoutes::seen(state_dir, parts),
            "/api/welcome" => WelcomeRoutes::welcome(state_dir, parts),
            "/api/update/line" => UpdatePress::line(state_dir, parts),
            "/api/whatsnew" => UpdatePress::whatsnew(parts, ask),
            "/api/usage" => UsagePress::usage(state_dir, parts),
            _ if Self::has_post(route) => (
                405,
                json!({"error": "method not allowed", "message": "Use POST for this address."}),
            ),
            _ => Self::not_yet(),
        }
    }

    fn post_ticket(route: &str) -> Option<prw_action::action::TicketWord> {
        use prw_action::action::TicketWord;
        match route {
            "/api/tickets/jiramove" => Some(TicketWord::JiraMove),
            "/api/tickets/build" => Some(TicketWord::Build),
            "/api/tickets/start" => Some(TicketWord::Start),
            "/api/tickets/mine" => Some(TicketWord::Mine),
            "/api/tickets/stop" => Some(TicketWord::Stop),
            "/api/tickets/resume" => Some(TicketWord::Resume),
            "/api/tickets/answer" => Some(TicketWord::Answer),
            "/api/tickets/mark" => Some(TicketWord::Mark),
            "/api/tickets/steps" => Some(TicketWord::Steps),
            "/api/tickets/comment-seen" => Some(TicketWord::CommentSeen),
            "/api/tickets/auto" => Some(TicketWord::Auto),
            "/api/tickets/choose" => Some(TicketWord::Choose),
            "/api/tickets/question" => Some(TicketWord::Question),
            "/api/tickets/question-dismiss" => Some(TicketWord::QuestionDismiss),
            "/api/tickets/decision" => Some(TicketWord::Decision),
            _ => None,
        }
    }

    fn post_route(route: &str) -> Option<PostHandler> {
        match route {
            "/api/ui" => Some(|rt, req| Self::save_look(rt, req)),
            "/api/quit" => Some(|rt, _| {
                rt.request_quit();
                (200, json!({"ok": true}))
            }),
            "/api/teamcomments/post" => Some(|rt, req| FixPress::post(rt, req)),
            "/api/teamcomments/mark" => Some(|rt, req| FixPress::mark(rt, req)),
            "/api/settings/set" => Some(|rt, req| AccountRoutes::set(&rt.state_dir, req)),
            "/api/settings/github/token" => {
                Some(|rt, req| AccountRoutes::github_token(&*rt.parts, req))
            }
            "/api/settings/sign-in" => Some(|rt, req| AccountRoutes::sign_in_target(rt, req)),
            "/api/settings/sign-in/code" => Some(|rt, req| AccountRoutes::sign_in_code(rt, req)),
            "/api/settings/sign-in/cancel" => {
                Some(|rt, req| AccountRoutes::sign_in_cancel(rt, req))
            }
            "/api/settings/github/access" => {
                Some(|rt, _| AccountRoutes::access(&rt.state_dir, &*rt.parts))
            }
            "/api/settings/jira/test" => {
                Some(|rt, req| AccountRoutes::jira_test(&rt.state_dir, &*rt.parts, req))
            }
            "/api/settings/jira/login" => {
                Some(|rt, req| AccountRoutes::jira_login(&*rt.parts, req))
            }
            "/api/chat/open" => Some(ChatRoutes::open),
            "/api/chat/send" => Some(ChatRoutes::send),
            "/api/chat/stop" => Some(ChatRoutes::stop),
            "/api/chat/model" => Some(|rt, req| ChatRoutes::model(rt, req)),
            "/api/chat/close" => Some(ChatRoutes::close),
            "/api/chat/clear" => Some(ChatRoutes::clear),
            "/api/chat/undo" => Some(|rt, req| ChatRoutes::undo(rt, req)),
            "/api/chat/seen" => Some(|rt, req| ChatRoutes::seen(rt, req)),
            "/api/chat/widget" => Some(|rt, req| ChatRoutes::widget(rt, req)),
            "/api/chat/widget/close" => Some(|rt, req| ChatRoutes::widget_close(rt, req)),
            "/api/newticket/create" => Some(|rt, req| ChatRoutes::create(rt, req)),
            "/api/newticket/update" => Some(|rt, req| ChatRoutes::update(rt, req)),
            "/api/newticket/unlink" => Some(|rt, req| ChatRoutes::unlink(rt, req)),
            "/api/newticket/title" => Some(|rt, req| ChatRoutes::title(rt, req)),
            "/api/newticket/discard" => Some(|rt, req| ChatRoutes::discard(rt, req)),
            "/api/newticket/needed/open" => Some(|rt, req| ChatRoutes::needed_open(rt, req)),
            "/api/newticket/needed/dismiss" => Some(|rt, req| ChatRoutes::needed_dismiss(rt, req)),
            "/api/errors/acknowledge" => Some(|rt, req| Reports::acknowledge(rt, req)),
            "/api/activity/learned/undo" => Some(|rt, req| Reports::learned_undo(rt, req)),
            "/api/activity/learned/promote" => Some(|rt, req| Reports::learned_promote(rt, req)),
            "/api/page-error" => Some(|rt, req| Reports::page_error(&rt.state_dir, req)),
            "/api/repos/add" => Some(|rt, req| RepoRoutes::add(&rt.state_dir, req)),
            "/api/sessions/size" => Some(|rt, req| SessionRoutes::size(&*rt.parts, req)),
            "/api/sessions/keys" => Some(|rt, req| SessionRoutes::keys(&*rt.parts, req)),
            "/api/terminal/export" => Some(|rt, req| ExportPress::export(&rt.state_dir, req)),
            "/api/config" => Some(|rt, req| SettingsPress::save(&rt.state_dir, &*rt.parts, req)),
            "/api/config/rollback" => {
                Some(|rt, req| SettingsPress::rollback(&rt.state_dir, &*rt.parts, req))
            }
            "/api/rules/check" => Some(|_, req| SettingsPress::rules_check(req)),
            "/api/presets/preview" => {
                Some(|rt, req| SettingsPress::preset_preview(&rt.state_dir, req))
            }
            "/api/refs/fetch" => Some(|rt, _| SettingsPress::refs_fetch(&rt.state_dir, &*rt.parts)),
            "/api/setup/rules" => Some(|rt, _| SettingsPress::add_rules(&rt.state_dir)),
            "/api/settings/repos" => {
                Some(|rt, req| ToolRoutes::repos_press(&rt.state_dir, &*rt.parts, req))
            }
            "/api/settings/ai-provider/switch" => {
                Some(|rt, req| ToolRoutes::switch(&rt.state_dir, req))
            }
            "/api/settings/ai-provider/reveal" => {
                Some(|rt, req| ToolRoutes::reveal(&rt.state_dir, req))
            }
            "/api/settings/ai-provider/rules" => Some(|rt, _| ToolRoutes::rules(&rt.state_dir)),
            "/api/keys" => Some(|rt, req| KeyRoutes::keep(rt, req)),
            "/api/tickets/read" => Some(|rt, req| TicketRoutes::tab_read(rt, req)),
            "/api/tickets/jiramoves/read" => Some(|rt, _| TicketRoutes::moves(rt, true)),
            "/api/tickets/unclaim" => Some(|rt, req| {
                if req["ask"] == true {
                    TicketRoutes::claim_ask(&rt.state_dir, req)
                } else {
                    TicketRoutes::press(rt, prw_action::action::TicketWord::Unclaim, req)
                }
            }),
            "/api/tickets/instructions/add" => {
                Some(|rt, req| InstructRoutes::add(&rt.state_dir, req))
            }
            "/api/tickets/instructions/edit" => {
                Some(|rt, req| InstructRoutes::edit(&rt.state_dir, req))
            }
            "/api/tickets/instructions/remove" => {
                Some(|rt, req| InstructRoutes::remove(&rt.state_dir, req))
            }
            "/api/tickets/instructions/mine" => {
                Some(|rt, req| InstructRoutes::mine(&rt.state_dir, req))
            }
            "/api/tickets/instructions/learned/edit" => {
                Some(|rt, req| InstructRoutes::edit_learned(rt, req))
            }
            "/api/tickets/instructions/learned/remove" => {
                Some(|rt, req| InstructRoutes::remove_learned(rt, req))
            }
            "/api/update/check" => Some(|rt, _| UpdatePress::check(&rt.state_dir, &*rt.parts)),
            "/api/update" => Some(|rt, req| UpdatePress::apply(&rt.state_dir, &*rt.parts, req)),
            "/api/update/plus" => {
                Some(|rt, _| UpdatePress::install_plus(&rt.state_dir, &*rt.parts))
            }
            "/api/usage/mine" => {
                Some(|rt, req| UsagePress::open_mine(&rt.state_dir, &*rt.parts, req))
            }
            _ => None,
        }
    }

    fn has_post(route: &str) -> bool {
        matches!(route, "/api/action" | "/api/setup/uninstall")
            || MergePress::has_route(route)
            || SettingsPress::has_preset_route(route)
            || Self::post_ticket(route).is_some()
            || Self::post_route(route).is_some()
    }

    fn post_sync(runtime: &Arc<AppRuntime>, route: &str, request: &Value) -> (u16, Value) {
        if let Some(reply) = MergePress::handle(runtime, route, request) {
            return reply;
        }
        if let Some(reply) = SettingsPress::preset_change(&runtime.state_dir, route, request) {
            return reply;
        }
        if let Some(word) = Self::post_ticket(route) {
            return TicketRoutes::press(runtime, word, request);
        }
        match Self::post_route(route) {
            Some(handler) => handler(runtime, request),
            None => Self::not_yet(),
        }
    }

    pub fn look_on(conn: &Db) -> Value {
        let kept = keep::Keep::on(conn).serve_get("ui").ok().flatten();
        let saved: Value = kept
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| json!({}));
        let mut ui = serde_json::Map::new();
        for (key, fits) in LOOK {
            if let Some(value) = saved[key].as_str().filter(|value| fits(value)) {
                ui.insert(key.into(), json!(value));
            }
        }
        Value::Object(ui)
    }

    pub fn look(state_dir: &StateDir) -> Value {
        Store::open_read(&state_dir.db())
            .ok()
            .map_or_else(|| json!({}), |conn| Self::look_on(&conn))
    }

    fn read_look(state_dir: &StateDir) -> (u16, Value) {
        (200, json!({"ui": Self::look(state_dir)}))
    }

    fn save_look(runtime: &AppRuntime, request: &Value) -> (u16, Value) {
        let given: Vec<(&str, &str)> = LOOK
            .iter()
            .filter_map(|(key, _)| Some((*key, request[*key].as_str()?)))
            .collect();
        let wrong: Vec<&str> = LOOK
            .iter()
            .filter(|(key, fits)| {
                !request[*key].is_null() && !request[*key].as_str().is_some_and(fits)
            })
            .map(|(key, _)| *key)
            .collect();
        if given.is_empty() || !wrong.is_empty() {
            let said = if wrong.is_empty() {
                "nothing given".to_string()
            } else {
                wrong.join(", ")
            };
            return (
                400,
                json!({"ok": false, "message": format!("not kept: {said}")}),
            );
        }
        let mut ui = Self::look(&runtime.state_dir);
        for (key, value) in given {
            ui[key] = json!(value);
        }
        let saved = ui.to_string();
        match runtime.write_blocking(move |db| keep::Keep::on(db).serve_put("ui", &saved)) {
            Ok(Ok(())) => (200, json!({"ok": true, "ui": ui})),
            Ok(Err(why)) => (
                400,
                json!({"ok": false, "message": format!("not kept: {}", why.line)}),
            ),
            Err(why) => (
                400,
                json!({"ok": false, "message": format!("not kept: {why}")}),
            ),
        }
    }

    pub fn not_yet() -> (u16, Value) {
        (
            404,
            json!({"error": "not found", "message": "This address is not built into this app yet."}),
        )
    }
}
