use std::collections::HashMap;

use prw_answers::refusal::Refusal;
use prw_answers::whatsnew::{WhatsNew, WhatsNewAsk};
use prw_reads::addresses::ReadAddress;
use prw_store::registry::Registry;
use prw_types::failure::{refused, Failure};
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

use crate::historyroutes::HistoryRoutes;
use crate::parts::BackendParts;
use crate::reports::Reports;
use crate::routes::Backend;
use crate::runtime::AppRuntime;
use crate::updatepress::UpdatePress;
use crate::usagepress::UsagePress;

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

    fn dispatch_address(
        address: ReadAddress,
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        registry: &Registry,
        runtime: Option<&AppRuntime>,
        ask: &HashMap<String, String>,
    ) -> (u16, Value) {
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
            ReadAddress::Activity => {
                let get = |name: &str| ask.get(name).map_or("", String::as_str);
                Refusal::json_ok(&Reports::activity_query(
                    state_dir,
                    get("kind"),
                    get("repo"),
                    get("page"),
                ))
            }
            ReadAddress::Logs => Self::read_logs(state_dir, ask),
            ReadAddress::WhatsNew => Self::read_whatsnew(parts, ask),
            ReadAddress::Summary
            | ReadAddress::Status
            | ReadAddress::CheckSteps
            | ReadAddress::Sessions
            | ReadAddress::Tickets
            | ReadAddress::TicketsGroups
            | ReadAddress::TicketsComments
            | ReadAddress::TicketsInstructions
            | ReadAddress::TicketsJiraMoves
            | ReadAddress::NewTicketNeeded
            | ReadAddress::Runs
            | ReadAddress::Config
            | ReadAddress::Presets
            | ReadAddress::Refs
            | ReadAddress::ConfigUndo
            | ReadAddress::MyPrs
            | ReadAddress::Map
            | ReadAddress::MapReview
            | ReadAddress::Stages
            | ReadAddress::Chat
            | ReadAddress::TicketChat
            | ReadAddress::NewTicketDraft
            | ReadAddress::TicketsDraft
            | ReadAddress::Reviews
            | ReadAddress::Queue
            | ReadAddress::Panel
            | ReadAddress::Merged
            | ReadAddress::Recent
            | ReadAddress::Did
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
            | ReadAddress::UpdateLine => {
                Backend::get_inner(state_dir, parts, registry, runtime, address.path(), ask)
            }
        }
    }
}
