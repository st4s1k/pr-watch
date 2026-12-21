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
use serde::Serialize;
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
        let (route, ask) = Self::split_path(path);
        match ReadAddress::parse(route) {
            Some(address) => ReadCtx {
                state_dir,
                parts,
                registry,
                runtime: None,
                ask: &ask,
            }
            .dispatch(address),
            None => Self::not_yet(),
        }
    }

    pub fn get_live(runtime: &AppRuntime, path: &str) -> (u16, Value) {
        let (route, ask) = Self::split_path(path);
        match ReadAddress::parse(route) {
            Some(address) => ReadCtx {
                state_dir: &runtime.state_dir,
                parts: &*runtime.parts,
                registry: &runtime.registry,
                runtime: Some(runtime),
                ask: &ask,
            }
            .dispatch(address),
            None => Self::not_yet(),
        }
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

    fn not_yet() -> (u16, Value) {
        (
            404,
            json!({"error": "not found", "message": "This address is not built into this app yet."}),
        )
    }
}

struct ReadCtx<'a> {
    state_dir: &'a StateDir,
    parts: &'a dyn BackendParts,
    registry: &'a Registry,
    runtime: Option<&'a AppRuntime>,
    ask: &'a HashMap<String, String>,
}

impl ReadCtx<'_> {
    fn res<T: Serialize>(result: Result<T, Refusal>) -> (u16, Value) {
        Refusal::json_result(result)
    }

    fn get(&self, name: &str) -> &str {
        self.ask.get(name).map_or("", String::as_str)
    }

    fn opt(&self, name: &str) -> Option<&str> {
        self.ask
            .get(name)
            .filter(|v| !v.is_empty())
            .map(String::as_str)
    }

    fn csv(&self, name: &str) -> Vec<&str> {
        self.get(name)
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect()
    }

    fn flag(&self, name: &str) -> bool {
        self.ask.get(name).is_some_and(|v| v == "1" || v == "true")
    }

    fn pr(&self) -> PrKey {
        let number = self
            .ask
            .get("number")
            .and_then(|n| n.parse().ok())
            .unwrap_or_default();
        self.ask
            .get("repo")
            .and_then(|repo| repo.parse().ok())
            .map_or_else(|| PrKey::empty(number), |repo| PrKey::new(repo, number))
    }

    fn dispatch(&self, address: ReadAddress) -> (u16, Value) {
        use ReadAddress as A;
        let (sd, reg, parts, rt) = (self.state_dir, self.registry, self.parts, self.runtime);
        match address {
            A::Summary => Self::res(CardRoutes::summary_typed(sd, reg, parts)),
            A::Status => self.status(),
            A::CheckSteps => (200, Buttons::steps_typed(sd)),
            A::Sessions => self.sessions(),
            A::Tickets => self.tickets(),
            A::TicketsGroups => Self::res(TicketRoutes::groups_typed(sd, parts, &self.csv("keys"))),
            A::TicketsComments => self.ticket_comments(),
            A::TicketsInstructions => Self::res(InstructRoutes::list_typed(sd)),
            A::TicketsJiraMoves => self.ticket_moves(),
            A::NewTicketNeeded => Self::res(ChatRoutes::needed_typed(sd, parts)),
            A::Activity => self.activity(),
            A::Errors => Self::res(Reports::errors_typed(sd)),
            A::Health => self.health(),
            A::Logs => self.logs(),
            A::Runs => Self::res(RunPicker::runs_query(sd, self.ask)),
            A::Usage => self.usage(),
            A::Config => Self::res(SettingsPress::config_typed(sd, parts)),
            A::Presets => Self::res(SettingsPress::presets_list_typed(sd)),
            A::Refs => Self::res(SettingsPress::refs_list_typed(sd)),
            A::ConfigUndo => Self::res(SettingsPress::undo_preview_typed(sd, parts)),
            A::MyPrs => Self::res(CardRoutes::my_prs_typed(sd, reg, parts, rt)),
            A::Map => self.map(),
            A::MapReview => Self::res(MapRoutes::reviewed_typed(sd, reg, &self.pr())),
            A::Stages => self.stages(),
            A::Chat => self.chat(),
            A::TicketChat => {
                Self::res(ChatRoutes::ticket_chats_typed(sd, parts, &self.csv("keys")))
            }
            A::NewTicketDraft => self.newticket_draft(),
            A::TicketsDraft => self.ticket_draft(),
            A::WhatsNew => self.whatsnew(),
            A::Reviews => Self::res(CardRoutes::reviews_typed(sd, reg, parts, rt)),
            A::Queue => Self::res(CardRoutes::queue_typed(sd, reg, parts, rt)),
            A::Panel => Self::res(CardRoutes::panel_typed(sd, reg, parts, rt)),
            A::Merged => self.merged(),
            A::History => self.history(),
            A::Recent => self.recent(),
            A::Did => Self::res(RunPicker::did_query(sd, self.ask)),
            A::SessionsScreen => self.session_screen(),
            A::Settings => self.settings(),
            A::SettingsFields => {
                Self::res(AccountRoutes::fields_typed(sd, parts, self.get("find")))
            }
            A::SettingsRepos => Self::res(ToolRoutes::repos_typed(sd, parts)),
            A::SettingsAiProvider => Self::res(ToolRoutes::claude_typed(sd)),
            A::SettingsAiProviderHow => Self::res(ToolRoutes::how_typed(sd, self.get("name"))),
            A::SettingsUndo => Self::res(ToolRoutes::undo_typed(sd, parts)),
            A::Keys => Self::res(KeyRoutes::read_typed(sd)),
            A::Ui => Refusal::json_ok(&LookPress::read_typed(sd)),
            A::ReposSeen => Self::res(RepoRoutes::seen_typed(sd, parts)),
            A::Welcome => Self::res(WelcomeRoutes::welcome_typed(sd, parts)),
            A::UpdateLine => Self::res(UpdatePress::line_typed(sd, parts, self.runtime)),
        }
    }

    fn status(&self) -> (u16, Value) {
        match self.runtime {
            Some(rt) => Self::res(CardRoutes::status_typed(rt)),
            None => CardRoutes::read_state(self.state_dir, self.registry, self.parts, None)
                .map_or_else(
                    |why| Refusal::failed(why.to_string()).status_and_json(),
                    |(_, state)| (200, state),
                ),
        }
    }

    fn merged(&self) -> (u16, Value) {
        Self::res(CardRoutes::merged_typed(
            self.state_dir,
            self.registry,
            self.parts,
            self.runtime,
            self.ask.get("repo").map(String::as_str),
        ))
    }

    fn recent(&self) -> (u16, Value) {
        let recent_ask = RecentAsk {
            repo: self.opt("repo").map(str::to_string),
            page: self.get("page").parse().unwrap_or(1),
        };
        Self::res(CardRoutes::recent_typed(
            self.state_dir,
            self.registry,
            self.parts,
            self.runtime,
            &recent_ask,
        ))
    }

    fn map(&self) -> (u16, Value) {
        let target = self.ask.get("ticket").map_or_else(
            || MapTarget::Pr(self.pr()),
            |ticket| MapTarget::Ticket(ticket.clone()),
        );
        Self::res(MapRoutes::map_typed(self.state_dir, self.registry, &target))
    }

    fn stages(&self) -> (u16, Value) {
        let target = if self.ask.contains_key("review") {
            StagesTarget::Review(self.pr())
        } else if let Some(ticket) = self.ask.get("ticket") {
            StagesTarget::Ticket(ticket.clone())
        } else {
            StagesTarget::Pr(self.pr())
        };
        Self::res(MapRoutes::stages_typed(
            self.state_dir,
            self.registry,
            &target,
        ))
    }

    fn history(&self) -> (u16, Value) {
        Self::res(HistoryRoutes::history_typed(
            self.state_dir,
            self.registry,
            self.parts,
            self.runtime,
            self.flag("open"),
        ))
    }

    fn usage(&self) -> (u16, Value) {
        match UsagePress::usage_typed(self.state_dir, self.parts) {
            Ok(answer) => Refusal::json_ok(&answer),
            Err(refusal) => (200, json!({"ok": false, "message": refusal.words})),
        }
    }

    fn health(&self) -> (u16, Value) {
        let fresh = self.ask.get("fresh").is_some_and(|v| v == "1");
        Refusal::json_ok(&Reports::health_typed(
            self.state_dir,
            self.registry,
            self.parts,
            fresh,
        ))
    }

    fn activity(&self) -> (u16, Value) {
        Refusal::json_ok(&Reports::activity_query(
            self.state_dir,
            self.get("kind"),
            self.get("repo"),
            self.get("page"),
        ))
    }

    fn logs(&self) -> (u16, Value) {
        let Some(logs_ask) = prw_activity::logs::Ask::of(self.ask) else {
            return (
                400,
                json!({"error": "which log? name=events or errors, and after or before as a number"}),
            );
        };
        Self::res(Reports::logs_sheet_ask(self.state_dir, &logs_ask))
    }

    fn whatsnew(&self) -> (u16, Value) {
        let whatsnew_ask = if let Some(wanted) = self.ask.get("since") {
            WhatsNewAsk::Since(wanted.clone())
        } else if let Some(wanted) = self.ask.get("at") {
            WhatsNewAsk::At(wanted.clone())
        } else if let Some(wanted) = self.ask.get("before") {
            WhatsNewAsk::Before(wanted.clone())
        } else {
            return Refusal::json_ok(&WhatsNew {
                ok: false,
                entries: Vec::new(),
                more: false,
                message: "ask since, at or before".into(),
            });
        };
        Refusal::json_ok(&UpdatePress::whatsnew_typed(self.parts, &whatsnew_ask))
    }

    fn tickets(&self) -> (u16, Value) {
        match TicketRoutes::tab_typed(self.state_dir, self.parts) {
            Ok(tickets) => Refusal::json_ok(&tickets),
            Err(refusal) => (200, json!({"ok": false, "message": refusal.words})),
        }
    }

    fn ticket_comments(&self) -> (u16, Value) {
        match TicketRoutes::comments_typed(self.state_dir, self.parts, self.get("key")) {
            Ok(comments) => (200, comments.to_read_json()),
            Err(refusal) => refusal.status_and_json(),
        }
    }

    fn ticket_moves(&self) -> (u16, Value) {
        match self.runtime {
            Some(rt) => Self::res(TicketRoutes::moves_typed(rt, false)),
            None => Self::res(TicketRoutes::moves_read_only_typed(self.state_dir)),
        }
    }

    fn ticket_draft(&self) -> (u16, Value) {
        match InstructRoutes::draft_typed(self.state_dir, self.get("key"), self.get("name")) {
            Ok(file) => (
                200,
                json!({"ok": true, "name": file.name, "text": file.text}),
            ),
            Err(refusal) => refusal.status_and_json(),
        }
    }

    fn newticket_draft(&self) -> (u16, Value) {
        match ChatRoutes::draft_typed(self.state_dir, self.parts, self.get("chat")) {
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

    fn chat(&self) -> (u16, Value) {
        let since = self.get("since").parse().unwrap_or(0);
        Self::res(ChatRoutes::read_typed(
            self.state_dir,
            self.parts,
            self.get("id"),
            since,
        ))
    }

    fn sessions(&self) -> (u16, Value) {
        let page = self.get("page").parse().unwrap_or(1);
        Self::res(SessionRoutes::list_typed(self.state_dir, self.parts, page))
    }

    fn session_screen(&self) -> (u16, Value) {
        match SessionRoutes::screen_typed(
            self.state_dir,
            self.parts,
            self.get("id"),
            self.get("since"),
        ) {
            Ok(screen) => Refusal::json_ok(&screen),
            Err(refusal) => refusal.status_and_json(),
        }
    }

    fn settings(&self) -> (u16, Value) {
        Self::res(AccountRoutes::settings_typed(
            self.state_dir,
            self.parts,
            self.runtime.map(|r| &r.sign_in),
        ))
    }
}
