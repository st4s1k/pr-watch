use std::collections::HashMap;

use prw_answers::actions::{MapTarget, StagesTarget};
use prw_answers::newticket::DraftRead;
use prw_answers::recent::RecentAsk;
use prw_answers::refusal::Refusal;
use prw_answers::whatsnew::{WhatsNew, WhatsNewAsk};
use prw_reads::addresses::ReadAddress;
use prw_store::registry::Registry;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::accountspress::AccountRoutes;
use crate::action::Buttons;
use crate::cards::CardRoutes;
use crate::chatroutes::ChatRoutes;
use crate::historyroutes::HistoryRoutes;
use crate::instructroutes::InstructRoutes;
use crate::keyspress::KeyRoutes;
use crate::lookpress::LookPress;
use crate::maproutes::MapRoutes;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::repospress::RepoRoutes;
use crate::routes::Backend;
use crate::runs::RunPicker;
use crate::runtime::AppRuntime;
use crate::sessions::SessionRoutes;
use crate::settingspress::SettingsPress;
use crate::tickets::TicketRoutes;
use crate::toolspress::ToolRoutes;
use crate::updatepress::UpdatePress;
use crate::usagepress::UsagePress;
use crate::welcomepress::WelcomeRoutes;

pub struct ReadPath;

impl ReadPath {
    pub fn get(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        path: &str,
    ) -> (u16, Value) {
        let (route, ask) = Backend::split_path(path);
        Self::dispatch(state_dir, parts, registry, None, route, &ask)
    }

    pub fn get_live(runtime: &AppRuntime, path: &str) -> (u16, Value) {
        let (route, ask) = Backend::split_path(path);
        Self::dispatch(
            &runtime.state_dir,
            &*runtime.parts,
            &runtime.registry,
            Some(runtime),
            route,
            &ask,
        )
    }

    pub fn read(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        path: &str,
    ) -> Result<String, Failure> {
        let (status, body) = Self::get(state_dir, parts, registry, path);
        if status == 200 {
            Ok(body.to_string())
        } else {
            Err(refused(format!("{path} answered {status}: {body}")))
        }
    }

    fn dispatch(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
        route: &str,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        match ReadAddress::parse(route) {
            Some(address) => {
                Self::dispatch_address(address, state_dir, parts, registry, runtime, ask)
            }
            None if Backend::has_post(route) => (
                405,
                json!({"error": "method not allowed", "message": "Use POST for this address."}),
            ),
            None => Backend::not_yet(),
        }
    }

    fn read_logs(state_dir: &StateDir, ask: &HashMap<String, String>) -> (u16, Value) {
        let Some(logs_ask) = prw_activity::logs::Ask::of(ask) else {
            return (
                400,
                json!({"error": "which log? name=events or errors, and after or before as a number"}),
            );
        };
        Refusal::json_result(Reports::logs_sheet_ask(state_dir, &logs_ask))
    }

    fn read_whatsnew(parts: &dyn BackendParts, ask: &HashMap<String, String>) -> (u16, Value) {
        let whatsnew_ask = if let Some(wanted) = ask.get("since") {
            WhatsNewAsk::Since(wanted.clone())
        } else if let Some(wanted) = ask.get("at") {
            WhatsNewAsk::At(wanted.clone())
        } else if let Some(wanted) = ask.get("before") {
            WhatsNewAsk::Before(wanted.clone())
        } else {
            return Refusal::json_ok(&WhatsNew {
                ok: false,
                entries: Vec::new(),
                more: false,
                message: "ask since, at or before".into(),
            });
        };
        Refusal::json_ok(&UpdatePress::whatsnew_typed(parts, &whatsnew_ask))
    }

    fn pr_from_ask(ask: &HashMap<String, String>) -> PrKey {
        let number = ask
            .get("number")
            .and_then(|n| n.parse().ok())
            .unwrap_or_default();
        ask.get("repo")
            .and_then(|repo| repo.parse().ok())
            .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
    }

    fn read_status(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
    ) -> (u16, Value) {
        match runtime {
            Some(rt) => Refusal::json_result(CardRoutes::status_typed(rt)),
            None => CardRoutes::read_state(state_dir, registry, parts, None).map_or_else(
                |why| Refusal::failed(why.to_string()).status_and_json(),
                |(_, state)| (200, state),
            ),
        }
    }

    fn read_recent(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let recent_ask = RecentAsk {
            repo: ask.get("repo").filter(|r| !r.is_empty()).cloned(),
            page: ask.get("page").and_then(|p| p.parse().ok()).unwrap_or(1),
        };
        Refusal::json_result(CardRoutes::recent_typed(
            state_dir,
            registry,
            parts,
            runtime,
            &recent_ask,
        ))
    }

    fn read_map(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let target = ask.get("ticket").map_or_else(
            || MapTarget::Pr(Self::pr_from_ask(ask)),
            |ticket| MapTarget::Ticket(ticket.clone()),
        );
        Refusal::json_result(MapRoutes::map_typed(state_dir, registry, &target))
    }

    fn read_stages(
        state_dir: &StateDir,
        registry: &Registry,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        let target = if ask.contains_key("review") {
            StagesTarget::Review(Self::pr_from_ask(ask))
        } else if let Some(ticket) = ask.get("ticket") {
            StagesTarget::Ticket(ticket.clone())
        } else {
            StagesTarget::Pr(Self::pr_from_ask(ask))
        };
        Refusal::json_result(MapRoutes::stages_typed(state_dir, registry, &target))
    }

    fn dispatch_part2(
        address: ReadAddress,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> Option<(u16, Value)> {
        Some(match address {
            ReadAddress::Status => Self::read_status(state_dir, parts, registry, runtime),
            ReadAddress::Summary => {
                Refusal::json_result(CardRoutes::summary_typed(state_dir, registry, parts))
            }
            ReadAddress::CheckSteps => (200, Buttons::steps_typed(state_dir)),
            ReadAddress::MyPrs => Refusal::json_result(CardRoutes::my_prs_typed(
                state_dir, registry, parts, runtime,
            )),
            ReadAddress::Reviews => Refusal::json_result(CardRoutes::reviews_typed(
                state_dir, registry, parts, runtime,
            )),
            ReadAddress::Queue => {
                Refusal::json_result(CardRoutes::queue_typed(state_dir, registry, parts, runtime))
            }
            ReadAddress::Panel => {
                Refusal::json_result(CardRoutes::panel_typed(state_dir, registry, parts, runtime))
            }
            ReadAddress::Merged => Refusal::json_result(CardRoutes::merged_typed(
                state_dir,
                registry,
                parts,
                runtime,
                ask.get("repo").map(String::as_str),
            )),
            ReadAddress::Recent => Self::read_recent(state_dir, parts, registry, runtime, ask),
            ReadAddress::Map => Self::read_map(state_dir, registry, ask),
            ReadAddress::MapReview => Refusal::json_result(MapRoutes::reviewed_typed(
                state_dir,
                registry,
                &Self::pr_from_ask(ask),
            )),
            ReadAddress::Stages => Self::read_stages(state_dir, registry, ask),
            ReadAddress::Runs => Refusal::json_result(RunPicker::runs_query(state_dir, ask)),
            ReadAddress::Did => Refusal::json_result(RunPicker::did_query(state_dir, ask)),
            ReadAddress::History
            | ReadAddress::Usage
            | ReadAddress::Errors
            | ReadAddress::Health
            | ReadAddress::Activity
            | ReadAddress::Logs
            | ReadAddress::WhatsNew
            | ReadAddress::Tickets
            | ReadAddress::TicketsGroups
            | ReadAddress::TicketsComments
            | ReadAddress::TicketsInstructions
            | ReadAddress::TicketsJiraMoves
            | ReadAddress::NewTicketNeeded
            | ReadAddress::NewTicketDraft
            | ReadAddress::TicketsDraft
            | ReadAddress::Sessions
            | ReadAddress::Config
            | ReadAddress::Presets
            | ReadAddress::Refs
            | ReadAddress::ConfigUndo
            | ReadAddress::Chat
            | ReadAddress::TicketChat
            | ReadAddress::SessionsScreen
            | ReadAddress::Settings
            | ReadAddress::SettingsFields
            | ReadAddress::SettingsRepos
            | ReadAddress::SettingsAiProvider
            | ReadAddress::SettingsAiProviderHow
            | ReadAddress::SettingsUndo
            | ReadAddress::Keys
            | ReadAddress::Ui
            | ReadAddress::ReposSeen
            | ReadAddress::Welcome
            | ReadAddress::UpdateLine => return None,
        })
    }

    fn read_newticket_draft(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        chat: &str,
    ) -> (u16, Value) {
        match ChatRoutes::draft_typed(state_dir, parts, chat) {
            Ok(DraftRead::Draft(draft)) => {
                let mut value = serde_json::to_value(draft).unwrap_or(Value::Null);
                if let Some(map) = value.as_object_mut() {
                    map.insert("ok".into(), json!(true));
                }
                (200, value)
            }
            Ok(DraftRead::Written(written)) => (
                404,
                json!({"ok": false, "message": "That draft is not there.", "written": written}),
            ),
            Ok(DraftRead::Missing) => {
                Refusal::not_found("That draft is not there.").status_and_json()
            }
            Err(refusal) => refusal.status_and_json(),
        }
    }

    fn dispatch_part3(
        address: ReadAddress,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> Option<(u16, Value)> {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        Some(match address {
            ReadAddress::Tickets => match TicketRoutes::tab_typed(state_dir, parts) {
                Ok(tickets) => Refusal::json_ok(&tickets),
                Err(refusal) => (200, json!({"ok": false, "message": refusal.words})),
            },
            ReadAddress::TicketsGroups => {
                let asked: Vec<&str> = get("keys")
                    .split(',')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .collect();
                Refusal::json_result(TicketRoutes::groups_typed(state_dir, parts, &asked))
            }
            ReadAddress::TicketsComments => {
                match TicketRoutes::comments_typed(state_dir, parts, get("key")) {
                    Ok(comments) => (200, comments.to_read_json()),
                    Err(refusal) => refusal.status_and_json(),
                }
            }
            ReadAddress::TicketsJiraMoves => match runtime {
                Some(rt) => Refusal::json_result(TicketRoutes::moves_typed(rt, false)),
                None => Refusal::json_result(TicketRoutes::moves_read_only_typed(state_dir)),
            },
            ReadAddress::TicketsInstructions => {
                Refusal::json_result(InstructRoutes::list_typed(state_dir))
            }
            ReadAddress::TicketsDraft => {
                match InstructRoutes::draft_typed(state_dir, get("key"), get("name")) {
                    Ok(file) => (
                        200,
                        json!({"ok": true, "name": file.name, "text": file.text}),
                    ),
                    Err(refusal) => refusal.status_and_json(),
                }
            }
            ReadAddress::NewTicketDraft => {
                Self::read_newticket_draft(state_dir, parts, get("chat"))
            }
            ReadAddress::NewTicketNeeded => {
                Refusal::json_result(ChatRoutes::needed_typed(state_dir, parts))
            }
            ReadAddress::Status
            | ReadAddress::Summary
            | ReadAddress::CheckSteps
            | ReadAddress::MyPrs
            | ReadAddress::Reviews
            | ReadAddress::Queue
            | ReadAddress::Panel
            | ReadAddress::Merged
            | ReadAddress::Recent
            | ReadAddress::Map
            | ReadAddress::MapReview
            | ReadAddress::Stages
            | ReadAddress::Runs
            | ReadAddress::Did
            | ReadAddress::History
            | ReadAddress::Usage
            | ReadAddress::Errors
            | ReadAddress::Health
            | ReadAddress::Activity
            | ReadAddress::Logs
            | ReadAddress::WhatsNew
            | ReadAddress::Sessions
            | ReadAddress::Config
            | ReadAddress::Presets
            | ReadAddress::Refs
            | ReadAddress::ConfigUndo
            | ReadAddress::Chat
            | ReadAddress::TicketChat
            | ReadAddress::SessionsScreen
            | ReadAddress::Settings
            | ReadAddress::SettingsFields
            | ReadAddress::SettingsRepos
            | ReadAddress::SettingsAiProvider
            | ReadAddress::SettingsAiProviderHow
            | ReadAddress::SettingsUndo
            | ReadAddress::Keys
            | ReadAddress::Ui
            | ReadAddress::ReposSeen
            | ReadAddress::Welcome
            | ReadAddress::UpdateLine => return None,
        })
    }

    fn dispatch_part4(
        address: ReadAddress,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        ask: &HashMap<String, String>,
    ) -> Option<(u16, Value)> {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        Some(match address {
            ReadAddress::Chat => {
                let since = get("since").parse().unwrap_or(0);
                Refusal::json_result(ChatRoutes::read_typed(state_dir, parts, get("id"), since))
            }
            ReadAddress::TicketChat => {
                let wanted: Vec<&str> = get("keys")
                    .split(',')
                    .map(str::trim)
                    .filter(|key| !key.is_empty())
                    .collect();
                Refusal::json_result(ChatRoutes::ticket_chats_typed(state_dir, parts, &wanted))
            }
            ReadAddress::Sessions => {
                let page = get("page").parse().unwrap_or(1);
                Refusal::json_result(SessionRoutes::list_typed(state_dir, parts, page))
            }
            ReadAddress::SessionsScreen => {
                match SessionRoutes::screen_typed(state_dir, parts, get("id"), get("since")) {
                    Ok(screen) => Refusal::json_ok(&screen),
                    Err(refusal) => refusal.status_and_json(),
                }
            }
            ReadAddress::Status
            | ReadAddress::Summary
            | ReadAddress::CheckSteps
            | ReadAddress::MyPrs
            | ReadAddress::Reviews
            | ReadAddress::Queue
            | ReadAddress::Panel
            | ReadAddress::Merged
            | ReadAddress::Recent
            | ReadAddress::Map
            | ReadAddress::MapReview
            | ReadAddress::Stages
            | ReadAddress::Runs
            | ReadAddress::Did
            | ReadAddress::History
            | ReadAddress::Usage
            | ReadAddress::Errors
            | ReadAddress::Health
            | ReadAddress::Activity
            | ReadAddress::Logs
            | ReadAddress::WhatsNew
            | ReadAddress::Tickets
            | ReadAddress::TicketsGroups
            | ReadAddress::TicketsComments
            | ReadAddress::TicketsInstructions
            | ReadAddress::TicketsJiraMoves
            | ReadAddress::NewTicketNeeded
            | ReadAddress::NewTicketDraft
            | ReadAddress::TicketsDraft
            | ReadAddress::Config
            | ReadAddress::Presets
            | ReadAddress::Refs
            | ReadAddress::ConfigUndo
            | ReadAddress::Settings
            | ReadAddress::SettingsFields
            | ReadAddress::SettingsRepos
            | ReadAddress::SettingsAiProvider
            | ReadAddress::SettingsAiProviderHow
            | ReadAddress::SettingsUndo
            | ReadAddress::Keys
            | ReadAddress::Ui
            | ReadAddress::ReposSeen
            | ReadAddress::Welcome
            | ReadAddress::UpdateLine => return None,
        })
    }

    fn dispatch_part5(
        address: ReadAddress,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> Option<(u16, Value)> {
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        Some(match address {
            ReadAddress::Config => {
                Refusal::json_result(SettingsPress::config_typed(state_dir, parts))
            }
            ReadAddress::ConfigUndo => {
                Refusal::json_result(SettingsPress::undo_preview_typed(state_dir, parts))
            }
            ReadAddress::Presets => {
                Refusal::json_result(SettingsPress::presets_list_typed(state_dir))
            }
            ReadAddress::Refs => Refusal::json_result(SettingsPress::refs_list_typed(state_dir)),
            ReadAddress::Settings => Refusal::json_result(AccountRoutes::settings_typed(
                state_dir,
                parts,
                runtime.map(|r| &r.sign_in),
            )),
            ReadAddress::SettingsFields => {
                Refusal::json_result(AccountRoutes::fields_typed(state_dir, parts, get("find")))
            }
            ReadAddress::SettingsRepos => {
                Refusal::json_result(ToolRoutes::repos_typed(state_dir, parts))
            }
            ReadAddress::SettingsAiProvider => {
                Refusal::json_result(ToolRoutes::claude_typed(state_dir))
            }
            ReadAddress::SettingsAiProviderHow => {
                Refusal::json_result(ToolRoutes::how_typed(state_dir, get("name")))
            }
            ReadAddress::SettingsUndo => {
                Refusal::json_result(ToolRoutes::undo_typed(state_dir, parts))
            }
            ReadAddress::Keys => Refusal::json_result(KeyRoutes::read_typed(state_dir)),
            ReadAddress::Ui => Refusal::json_ok(&LookPress::read_typed(state_dir)),
            ReadAddress::ReposSeen => {
                Refusal::json_result(RepoRoutes::seen_typed(state_dir, parts))
            }
            ReadAddress::Welcome => {
                Refusal::json_result(WelcomeRoutes::welcome_typed(state_dir, parts))
            }
            ReadAddress::UpdateLine => {
                Refusal::json_result(UpdatePress::line_typed(state_dir, parts))
            }
            ReadAddress::Status
            | ReadAddress::Summary
            | ReadAddress::CheckSteps
            | ReadAddress::MyPrs
            | ReadAddress::Reviews
            | ReadAddress::Queue
            | ReadAddress::Panel
            | ReadAddress::Merged
            | ReadAddress::Recent
            | ReadAddress::Map
            | ReadAddress::MapReview
            | ReadAddress::Stages
            | ReadAddress::Runs
            | ReadAddress::Did
            | ReadAddress::History
            | ReadAddress::Usage
            | ReadAddress::Errors
            | ReadAddress::Health
            | ReadAddress::Activity
            | ReadAddress::Logs
            | ReadAddress::WhatsNew
            | ReadAddress::Tickets
            | ReadAddress::TicketsGroups
            | ReadAddress::TicketsComments
            | ReadAddress::TicketsInstructions
            | ReadAddress::TicketsJiraMoves
            | ReadAddress::NewTicketNeeded
            | ReadAddress::NewTicketDraft
            | ReadAddress::TicketsDraft
            | ReadAddress::Chat
            | ReadAddress::TicketChat
            | ReadAddress::Sessions
            | ReadAddress::SessionsScreen => return None,
        })
    }

    fn dispatch_address(
        address: ReadAddress,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
        if let Some(reply) = Self::dispatch_part2(address, state_dir, parts, registry, runtime, ask)
        {
            return reply;
        }
        if let Some(reply) = Self::dispatch_part3(address, state_dir, parts, runtime, ask) {
            return reply;
        }
        if let Some(reply) = Self::dispatch_part4(address, state_dir, parts, ask) {
            return reply;
        }
        if let Some(reply) = Self::dispatch_part5(address, state_dir, parts, runtime, ask) {
            return reply;
        }
        let get = |name: &str| ask.get(name).map_or("", String::as_str);
        match address {
            ReadAddress::History => {
                let open = ask.get("open").is_some_and(|v| v == "1" || v == "true");
                Refusal::json_result(HistoryRoutes::history_typed(
                    state_dir, registry, parts, runtime, open,
                ))
            }
            ReadAddress::Usage => match UsagePress::usage_typed(state_dir, parts) {
                Ok(answer) => Refusal::json_ok(&answer),
                Err(refusal) => (200, json!({"ok": false, "message": refusal.words})),
            },
            ReadAddress::Errors => Refusal::json_result(Reports::errors_typed(state_dir)),
            ReadAddress::Health => {
                let fresh = ask.get("fresh").is_some_and(|v| v == "1");
                Refusal::json_ok(&Reports::health_typed(state_dir, registry, parts, fresh))
            }
            ReadAddress::Activity => Refusal::json_ok(&Reports::activity_query(
                state_dir,
                get("kind"),
                get("repo"),
                get("page"),
            )),
            ReadAddress::Logs => Self::read_logs(state_dir, ask),
            ReadAddress::WhatsNew => Self::read_whatsnew(parts, ask),
            ReadAddress::Status
            | ReadAddress::Summary
            | ReadAddress::CheckSteps
            | ReadAddress::MyPrs
            | ReadAddress::Reviews
            | ReadAddress::Queue
            | ReadAddress::Panel
            | ReadAddress::Merged
            | ReadAddress::Recent
            | ReadAddress::Map
            | ReadAddress::MapReview
            | ReadAddress::Stages
            | ReadAddress::Runs
            | ReadAddress::Did
            | ReadAddress::Tickets
            | ReadAddress::TicketsGroups
            | ReadAddress::TicketsComments
            | ReadAddress::TicketsInstructions
            | ReadAddress::TicketsJiraMoves
            | ReadAddress::NewTicketNeeded
            | ReadAddress::NewTicketDraft
            | ReadAddress::TicketsDraft
            | ReadAddress::Chat
            | ReadAddress::TicketChat
            | ReadAddress::Sessions
            | ReadAddress::SessionsScreen
            | ReadAddress::Config
            | ReadAddress::Presets
            | ReadAddress::Refs
            | ReadAddress::ConfigUndo
            | ReadAddress::Settings
            | ReadAddress::SettingsFields
            | ReadAddress::SettingsRepos
            | ReadAddress::SettingsAiProvider
            | ReadAddress::SettingsAiProviderHow
            | ReadAddress::SettingsUndo
            | ReadAddress::Keys
            | ReadAddress::Ui
            | ReadAddress::ReposSeen
            | ReadAddress::Welcome
            | ReadAddress::UpdateLine => unreachable!(),
        }
    }
}
