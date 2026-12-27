use crate::accounts::{Access, Accounts, HostLogin};
use crate::appearance::{Appearance, AppearanceSection, AppearanceState, LookRow};
use crate::ask::Ask;
use crate::autopick::AutoPickState;
use crate::fields::{FieldPart, FieldsState};
use crate::fieldssection::FieldsSection;
use crate::folds::Folds;
use crate::framelayout::ChatTabSide;
use crate::jirasettings::{JiraSection, JiraState};
use crate::keysettings::{KeysSection, KeysState};
use crate::longlist::LongList;
use crate::prw::Prw;
use crate::reading::Reading;
use crate::savequeue::SaveQueue;
use crate::selfacting::SelfActing;
use crate::settingrow::SettingRow;
use crate::tokenrow::{GithubTokens, TokenRow};
use crate::toolparts;
use crate::tools::{ToolAsk, Tools};
use crate::undodialog::UndoDialog;
use crate::uninstalldialog::UninstallDialog;
use crate::updatecheck::UpdateCheck;
use eframe::egui::{self, CentralPanel, Frame, Panel, RichText, ScrollArea, Ui};
use prw_answers::settings::ModelsSnapshot;
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Receiver;

pub const SIGN_IN_EVERY: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReposTab {
    #[default]
    Repos,
    Rules,
    GroupsPresets,
}

impl ReposTab {
    pub const ALL: [(ReposTab, &'static str); 3] = [
        (ReposTab::Repos, "Repos"),
        (ReposTab::Rules, "Rules"),
        (ReposTab::GroupsPresets, "Groups & presets"),
    ];

    pub fn includes(self, name: &str) -> bool {
        match self {
            ReposTab::Repos => matches!(name, "Repos" | "Reference repos"),
            ReposTab::Rules => matches!(name, "Rules" | "Effective settings"),
            ReposTab::GroupsPresets => matches!(name, "Groups" | "Team presets"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    #[default]
    General,
    Accounts,
    ReposRules,
    Reviews,
    MyPrs,
    Tickets,
    Claude,
    Shortcuts,
}

impl Section {
    pub const ALL: [Section; 8] = [
        Section::General,
        Section::Accounts,
        Section::ReposRules,
        Section::Reviews,
        Section::MyPrs,
        Section::Tickets,
        Section::Claude,
        Section::Shortcuts,
    ];

    pub const BASE: [Section; 6] = [
        Section::General,
        Section::Accounts,
        Section::ReposRules,
        Section::Reviews,
        Section::Claude,
        Section::Shortcuts,
    ];

    pub fn visible() -> &'static [Section] {
        if cfg!(feature = "plus") {
            &Self::ALL
        } else {
            &Self::BASE
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Accounts => "Accounts",
            Section::ReposRules => "Repos & rules",
            Section::Reviews => "Reviews",
            Section::MyPrs => "My PRs",
            Section::Tickets => "Tickets",
            Section::Claude => "AI provider",
            Section::Shortcuts => "Shortcuts",
        }
    }

    pub fn table_key(self) -> Option<&'static str> {
        match self {
            Section::General => Some("general"),
            Section::ReposRules => Some("repos"),
            Section::Reviews => Some("reviews"),
            Section::MyPrs => Some("mine"),
            Section::Tickets => Some("tickets"),
            Section::Claude => Some("claude"),
            Section::Accounts | Section::Shortcuts => None,
        }
    }

    fn needs_accounts(self) -> bool {
        matches!(self, Section::Accounts | Section::Claude)
    }

    pub fn search_words(self) -> &'static str {
        match self {
            Section::General => {
                "appearance theme dark light chat tabs vertical left right top checking interval notifications updates logs branch"
            }
            Section::Accounts => {
                if cfg!(feature = "plus") {
                    "github jira token sign in"
                } else {
                    "github token sign in"
                }
            }
            Section::Claude => "claude antigravity sign in model effort skills hooks instructions",
            Section::ReposRules
            | Section::Reviews
            | Section::MyPrs
            | Section::Tickets
            | Section::Shortcuts => "",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Section::General => {
                "Appearance, checking interval, working hours, notifications, and updates."
            }
            Section::Accounts => {
                if cfg!(feature = "plus") {
                    "Your GitHub and Jira sign-ins and repo access."
                } else {
                    "Your GitHub sign-in and repo access."
                }
            }
            Section::ReposRules => "The repos you watch, review rules, groups, and team presets.",
            Section::Reviews => {
                "Auto review switches, review level, and limits for teammates' PRs."
            }
            Section::MyPrs => "Auto review, fix, push, rebase, and merge for your own PRs.",
            Section::Tickets => "Ticket automation, Jira moves, and session limits.",
            Section::Claude => "AI providers, sign-ins, your instructions, models, and skills.",
            Section::Shortcuts => "The window's shortcuts. Press a key to change it.",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAsk {
    Read,
    Set {
        key: String,
        value: String,
    },
    TurnOn(SelfActing),
    SignIn(String),
    SendSignInCode {
        target: String,
        code: String,
    },
    SendSignInEnter(String),
    CancelSignIn(String),
    CheckAccess,
    TestJira {
        site: String,
        email: String,
        token: String,
    },
    SaveJiraLogin {
        email: String,
        token: String,
    },
    SaveGithubToken {
        host: String,
        token: String,
    },
    KeepKeys(BTreeMap<String, String>),
    ReadKeys,
    KeepLook(Appearance),
    ChatTabs(ChatTabSide),
    ReadLook,
    Tool(Box<ToolAsk>),
    Show(Section),
    CheckUpdates,
    Find(String),
    AutoPickModels,
    UndoAutoPick(ModelsSnapshot),
}

#[derive(Default)]
struct AfterSave {
    sign_in: Option<String>,
    check: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NarrowView {
    #[default]
    List,
    Section,
}

#[derive(Default)]
pub struct SettingsState {
    pub section: Section,
    pub narrow: NarrowView,
    pub repos_tab: ReposTab,
    pub repos_changed: bool,
    pub accounts: Option<Accounts>,
    pub read_failed: Option<String>,
    pub drafts: BTreeMap<String, String>,
    pub refusals: BTreeMap<String, String>,
    pub access: Option<Access>,
    pub jira: JiraState,
    pub github_tokens: GithubTokens,
    pub keys: KeysState,
    pub appearance: AppearanceState,
    pub update_check: UpdateCheck,
    pub fields: FieldsState,
    pub tools: Tools,
    pub auto_pick: AutoPickState,
    pub find: String,
    turning_on: Option<Ask<SelfActing>>,
    ensured: BTreeSet<Section>,
    editing: BTreeSet<String>,
    focused: BTreeSet<String>,
    started: bool,
    pub(crate) shown: crate::shown::Shown,
    read_at: Option<f64>,
    reread: bool,
    reading: Option<Receiver<Result<Accounts, String>>>,
    saving: SaveQueue<String>,
    pub(crate) sign_in_starting: BTreeMap<String, Receiver<Result<String, String>>>,
    pub(crate) sign_in_sending: BTreeMap<String, Receiver<Result<String, String>>>,
    pub(crate) sign_in_cancelling: BTreeMap<String, Receiver<Result<String, String>>>,
    after_save: AfterSave,
    pub(crate) sign_in_failed: BTreeMap<String, String>,
    pub(crate) sign_in_codes: BTreeMap<String, String>,
    checking_access: Option<Receiver<Result<Access, String>>>,
    access_failed: Option<String>,
}

impl SettingsState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn send(&mut self, ask: SettingsAsk, prw: &dyn Prw) {
        match ask {
            SettingsAsk::Read => {
                self.read(prw);
                self.fields.read(prw);
            }
            SettingsAsk::Set { key, value } => match self.turns_on(&key, &value) {
                Some(switch) => self.turning_on = Some(switch.question()),
                None => self.save(key, value, prw),
            },
            SettingsAsk::TurnOn(switch) => self.save(switch.key().into(), "true".into(), prw),
            SettingsAsk::SignIn(target) => {
                if self.sign_in_starting.contains_key(&target)
                    || self.after_save.sign_in.as_ref() == Some(&target)
                {
                    return;
                }
                self.sign_in_failed.remove(&target);
                self.sign_in_codes.remove(&target);
                if !self.saving.is_empty() {
                    self.after_save.sign_in = Some(target);
                    return;
                }
                self.sign_in_starting
                    .insert(target.clone(), prw.sign_in_target(target));
            }
            SettingsAsk::SendSignInCode { target, code } => {
                if self.sign_in_sending.contains_key(&target) {
                    return;
                }
                self.sign_in_failed.remove(&target);
                self.sign_in_sending
                    .insert(target.clone(), prw.send_sign_in_code(target, code));
            }
            SettingsAsk::SendSignInEnter(target) => {
                if self.sign_in_sending.contains_key(&target) {
                    return;
                }
                self.sign_in_failed.remove(&target);
                self.sign_in_sending
                    .insert(target.clone(), prw.send_sign_in_enter(target));
            }
            SettingsAsk::CancelSignIn(target) => {
                if self.sign_in_cancelling.contains_key(&target) {
                    return;
                }
                self.sign_in_failed.remove(&target);
                self.sign_in_codes.remove(&target);
                self.sign_in_cancelling
                    .insert(target.clone(), prw.cancel_sign_in(target));
            }
            SettingsAsk::CheckAccess => {
                if self.checking_access.is_some() || self.after_save.check {
                    return;
                }
                self.access_failed = None;
                if !self.saving.is_empty() {
                    self.after_save.check = true;
                    return;
                }
                self.checking_access = Some(prw.check_access());
            }
            SettingsAsk::TestJira { site, email, token } => {
                self.jira.start_test(site, email, token, prw);
            }
            SettingsAsk::SaveJiraLogin { email, token } => {
                self.jira.start_save(email, token, prw);
            }
            SettingsAsk::SaveGithubToken { host, token } => {
                self.github_tokens.start(host, token, prw);
            }
            SettingsAsk::KeepKeys(kept) => self.keys.keep(kept, prw),
            SettingsAsk::ReadKeys => self.keys.read(prw),
            SettingsAsk::KeepLook(look) => self.appearance.keep(look, prw),
            SettingsAsk::ChatTabs(_) => {}
            SettingsAsk::ReadLook => self.appearance.retry(prw),
            SettingsAsk::CheckUpdates => self.update_check.press(prw),
            SettingsAsk::Tool(ask) => self.tools.send(*ask, prw),
            SettingsAsk::Show(section) => self.tools.ensure(section, prw),
            SettingsAsk::Find(find) => {
                self.find = find;
                self.fields.read_found(self.find.clone(), prw);
            }
            SettingsAsk::AutoPickModels => self.auto_pick.start(prw),
            SettingsAsk::UndoAutoPick(snapshot) => self.auto_pick.undo(snapshot, prw),
        }
    }

    fn turns_on(&self, key: &str, value: &str) -> Option<SelfActing> {
        SelfActing::of(key).filter(|_| value == "true" && self.saved_value(key) != "true")
    }

    fn save(&mut self, key: String, value: String, prw: &dyn Prw) {
        self.clear_field_error(&key);
        self.drafts.insert(key.clone(), value.clone());
        self.saving
            .send(key, value, |k, v| prw.set_setting(k.clone(), v));
    }

    pub fn read(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            return;
        }
        self.reading = Some(prw.accounts());
    }

    fn read_fresh(&mut self, prw: &dyn Prw) {
        if self.reading.is_some() {
            self.reread = true;
            return;
        }
        self.reread = false;
        self.reading = Some(prw.accounts());
    }

    pub fn opened(&mut self, prw: &dyn Prw, shown: bool) {
        if self.shown.just_opened(shown) {
            if self.accounts.is_some() {
                self.read_fresh(prw);
            }
            if self.fields.answer.is_some() {
                self.fields.read(prw);
            }
            self.tools.repos.refresh(prw);
        }
    }

    pub fn file_changed(&mut self, stamp: &str, prw: &dyn Prw) {
        if stamp.is_empty() {
            return;
        }
        if self
            .accounts
            .as_ref()
            .is_some_and(|shown| shown.stamp != stamp)
        {
            self.read_fresh(prw);
        }
        if self
            .fields
            .answer
            .as_ref()
            .is_some_and(|shown| shown.stamp != stamp)
        {
            self.fields.read(prw);
        }
        let repos = &mut self.tools.repos;
        if repos
            .feed
            .answer
            .as_ref()
            .is_some_and(|shown| shown.stamp != stamp)
        {
            repos.reread(prw);
        }
    }

    fn poll_saving(&mut self, prw: &dyn Prw) -> bool {
        let mut reread = false;
        for landed in self.saving.poll(|k, v| prw.set_setting(k.clone(), v)) {
            match landed.result {
                Ok(_) => {
                    self.set_saved_value(&landed.key, landed.value.clone());
                    if !landed.has_next {
                        if self.drafts.get(&landed.key) == Some(&landed.value) {
                            self.drafts.remove(&landed.key);
                        }
                        reread = true;
                    }
                    self.clear_field_error(&landed.key);
                }
                Err(why) if !landed.has_next => {
                    if self.fields.is_chosen(&landed.key) {
                        self.drafts.remove(&landed.key);
                    }
                    self.refusals.insert(landed.key, why);
                    self.after_save.sign_in = None;
                    self.after_save.check = false;
                }
                Err(_) => {}
            }
        }
        reread
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> bool {
        let mut reread = self.poll_saving(prw);

        if self.saving.is_empty() {
            if let Some(target) = self.after_save.sign_in.take() {
                if !self.sign_in_starting.contains_key(&target) {
                    self.sign_in_failed.remove(&target);
                    self.sign_in_starting
                        .insert(target.clone(), prw.sign_in_target(target));
                }
            }
            if std::mem::take(&mut self.after_save.check) && self.checking_access.is_none() {
                self.access_failed = None;
                self.checking_access = Some(prw.check_access());
            }
        }

        if Self::poll_sign_in_map(
            &mut self.sign_in_starting,
            &mut self.sign_in_failed,
            None,
            "Sign-in ended without an answer",
        ) {
            reread = true;
        }
        if Self::poll_sign_in_map(
            &mut self.sign_in_sending,
            &mut self.sign_in_failed,
            Some(&mut self.sign_in_codes),
            "Sending code ended without an answer",
        ) {
            reread = true;
        }
        if Self::poll_sign_in_map(
            &mut self.sign_in_cancelling,
            &mut self.sign_in_failed,
            None,
            "Cancelling sign-in ended without an answer",
        ) {
            reread = true;
        }

        if let Some(rx) = &self.checking_access {
            if let Some(result) = Reading::recv(rx, "Checking GitHub access") {
                match result {
                    Ok(access) => {
                        self.access = Some(access);
                        self.access_failed = None;
                    }
                    Err(why) => {
                        self.access_failed = Some(why);
                    }
                }
                self.checking_access = None;
            }
        }

        reread |= self.poll_substates(prw);

        if reread {
            self.fields.read(prw);
            self.read_fresh(prw);
        }

        let mut landed = false;
        if let Some(rx) = &self.reading {
            let Some(result) = Reading::recv(rx, "Reading settings") else {
                return false;
            };
            self.read_at = Some(now);
            self.reading = None;
            match result {
                Ok(accounts) => {
                    self.accounts = Some(accounts);
                    self.read_failed = None;
                    landed = true;
                }
                Err(why) => {
                    self.read_failed = Some(why);
                }
            }
            if std::mem::take(&mut self.reread) {
                self.reading = Some(prw.accounts());
            }
            return landed;
        }

        if self.sign_in_running() && self.read_at.is_none_or(|at| now - at >= SIGN_IN_EVERY) {
            self.read(prw);
        }
        false
    }

    fn poll_substates(&mut self, prw: &dyn Prw) -> bool {
        let mut reread = false;
        if self.jira.poll(self.accounts.as_mut()) {
            reread = true;
        }
        if self.github_tokens.poll() {
            reread = true;
        }
        if self.auto_pick.poll() {
            reread = true;
        }
        self.keys.poll();
        self.appearance.poll();
        self.update_check.poll();
        self.fields.poll(prw);
        let polled = self.tools.poll(prw);
        if polled.fields {
            self.fields.read(prw);
        }
        if polled.undone {
            reread = true;
        }
        self.repos_changed |= polled.repos;
        reread
    }

    pub fn sign_in_running(&self) -> bool {
        let any_pending = !self.sign_in_starting.is_empty()
            || !self.sign_in_sending.is_empty()
            || !self.sign_in_cancelling.is_empty()
            || self.after_save.sign_in.is_some();
        let any_active = self.accounts.as_ref().is_some_and(|a| {
            a.provider
                .claude
                .sign_in
                .as_ref()
                .is_some_and(crate::accounts::SignIn::running)
                || a.provider
                    .agy
                    .as_ref()
                    .and_then(|agy| agy.sign_in.as_ref())
                    .is_some_and(crate::accounts::SignIn::running)
        });
        any_pending || any_active
    }

    pub(crate) fn row_signing_in(
        &self,
        target: &str,
        sign_in: Option<&crate::accounts::SignIn>,
    ) -> bool {
        self.sign_in_starting.contains_key(target)
            || self.after_save.sign_in.as_deref() == Some(target)
            || sign_in.is_some_and(crate::accounts::SignIn::running)
    }

    pub(crate) fn row_failure(
        &self,
        target: &str,
        sign_in: Option<&crate::accounts::SignIn>,
    ) -> Option<String> {
        self.sign_in_failed.get(target).cloned().or_else(|| {
            sign_in
                .filter(|s| s.failed())
                .map(crate::accounts::SignIn::failure_line)
        })
    }

    fn poll_sign_in_map(
        pending: &mut BTreeMap<String, Receiver<Result<String, String>>>,
        failed: &mut BTreeMap<String, String>,
        mut clear_codes: Option<&mut BTreeMap<String, String>>,
        disconnected: &str,
    ) -> bool {
        let mut reread = false;
        let mut kept = BTreeMap::new();
        for (target, rx) in std::mem::take(pending) {
            match Reading::<Result<String, String>>::recv_raw(&rx) {
                Some(Some(Ok(_))) => {
                    if let Some(codes) = clear_codes.as_deref_mut() {
                        codes.remove(&target);
                    }
                    reread = true;
                }
                Some(Some(Err(why))) => {
                    failed.insert(target, why);
                }
                None => {
                    kept.insert(target, rx);
                }
                Some(None) => {
                    failed.insert(target, disconnected.into());
                }
            }
        }
        *pending = kept;
        reread
    }

    pub fn next_sign_in_wait(&self, now: f64) -> Option<f64> {
        if self.reading.is_some() || !self.sign_in_running() {
            return None;
        }
        let left = self
            .read_at
            .map_or(0.0, |at| (SIGN_IN_EVERY - (now - at)).max(0.0));
        Some(left)
    }

    pub fn begin_frame(&mut self) {
        self.focused.clear();
        self.keys.begin_frame();
        self.tools.repos.edits.begin_frame();
    }

    pub fn finish_frame(&mut self, asks: &mut Vec<SettingsAsk>) {
        self.keys.finish_frame();
        let left: Vec<String> = self
            .editing
            .iter()
            .filter(|key| !self.focused.contains(*key))
            .cloned()
            .collect();
        for key in left {
            if let Some(ask) = self.flush_field(&key) {
                asks.insert(0, ask);
            }
        }
        self.tools
            .repos
            .edits
            .finish_frame(&mut self.tools.repos.drafts, asks);
        asks.sort_by_key(|ask| !matches!(ask, SettingsAsk::Set { .. }));
    }

    pub(crate) fn shown<'a>(&'a self, part: &'a FieldPart) -> &'a str {
        self.drafts.get(&part.key).unwrap_or(&part.value)
    }

    pub(crate) fn saved_value(&self, key: &str) -> &str {
        if let Some(value) = self.fields.value(key) {
            return value;
        }
        let Some(accounts) = &self.accounts else {
            return "";
        };
        match key {
            "jira_site" => &accounts.jira.site,
            "jira_team" => &accounts.jira.team,
            _ => "",
        }
    }

    fn set_saved_value(&mut self, key: &str, value: String) {
        self.fields.patch(key, &value);
        let Some(accounts) = &mut self.accounts else {
            return;
        };
        match key {
            "jira_site" => {
                let clean = value.trim().trim_end_matches('/').to_string();
                accounts.jira.signed_in = !clean.is_empty() && accounts.jira.token_saved;
                accounts.jira.site = clean;
            }
            "jira_team" => accounts.jira.team = value,
            _ => {}
        }
    }

    fn field_error(&self, key: &str) -> Option<&str> {
        self.refusals
            .get(key)
            .or_else(|| self.access.as_ref()?.fields.get(key))
            .map(String::as_str)
    }

    fn clear_field_error(&mut self, key: &str) {
        self.refusals.remove(key);
        let clear_access = if let Some(access) = &mut self.access {
            access.fields.remove(key);
            access.fields.is_empty() && access.lines.is_empty() && access.message.is_empty()
        } else {
            false
        };
        if clear_access {
            self.access = None;
        }
    }

    fn flush_field(&mut self, key: &str) -> Option<SettingsAsk> {
        if !self.editing.remove(key) {
            return None;
        }
        if self.saving.is_saving(key) {
            return None;
        }
        let text = self.drafts.get(key)?.clone();
        let trimmed = text.trim().to_string();
        if trimmed == self.saved_value(key).trim() {
            self.drafts.remove(key);
            self.refusals.remove(key);
            None
        } else {
            self.drafts.insert(key.into(), trimmed.clone());
            Some(SettingsAsk::Set {
                key: key.into(),
                value: trimmed,
            })
        }
    }

    pub fn provider_models(
        &self,
    ) -> (prw_core::cli::models::Models, prw_core::cli::models::Models) {
        use prw_core::cli::models::Models;
        self.fields.answer.as_ref().map_or_else(
            || (Models::claude(), Models::agy_defaults()),
            |fields| {
                let claude = if fields.models.claude.models.is_empty() {
                    Models::claude()
                } else {
                    Models::from_models(fields.models.claude.models.clone())
                };
                let agy = if fields.models.agy.models.is_empty() {
                    Models::agy_defaults()
                } else {
                    Models::from_models(fields.models.agy.models.clone())
                };
                (claude, agy)
            },
        )
    }

    pub(crate) fn edit(
        &mut self,
        ui: &mut Ui,
        key: &str,
        saved: &str,
        hint: &str,
        label: egui::Id,
        width: f32,
    ) -> Option<SettingsAsk> {
        self.edit_with(ui, key, saved, hint, width, |res, _| res.labelled_by(label))
    }

    pub(crate) fn edit_labeled(
        &mut self,
        ui: &mut Ui,
        key: &str,
        saved: &str,
        hint: &str,
        label: &str,
        width: f32,
    ) -> Option<SettingsAsk> {
        self.edit_with(ui, key, saved, hint, width, |res, text| {
            res.widget_info(|| {
                let mut info =
                    egui::WidgetInfo::labeled(egui::accesskit::Role::TextInput, true, label);
                info.current_text_value = Some(text.to_string());
                info
            });
            res
        })
    }

    fn edit_with(
        &mut self,
        ui: &mut Ui,
        key: &str,
        saved: &str,
        hint: &str,
        width: f32,
        attach: impl FnOnce(egui::Response, &str) -> egui::Response,
    ) -> Option<SettingsAsk> {
        let saving = self.saving.is_saving(key);
        let mut text = Cow::Borrowed(self.drafts.get(key).map_or(saved, String::as_str));
        let field = prw_ui::controls::field(&mut text)
            .hint_text(hint)
            .text_color_opt(self.field_error(key).map(|_| theme::tokens(ui.ctx()).red))
            .desired_width(width);
        let res = attach(ui.add_enabled(!saving, field), &text);
        let typed = res.changed().then(|| text.into_owned());
        if toolparts::take_escape(ui, &res) {
            self.drafts.remove(key);
            self.editing.remove(key);
            self.refusals.remove(key);
            return None;
        }
        let changed = typed.is_some();
        if let Some(typed) = typed {
            self.drafts.insert(key.into(), typed);
            self.clear_field_error(key);
        }
        if (res.has_focus() && self.field_error(key).is_none()) || changed {
            self.editing.insert(key.into());
        }
        if res.has_focus() && !res.lost_focus() {
            self.focused.insert(key.into());
        }
        if !saving && (res.lost_focus() || !res.has_focus()) {
            return self.flush_field(key);
        }
        None
    }

    pub(crate) fn status(&self, ui: &mut Ui, key: &str) {
        let t = theme::tokens(ui.ctx());
        if self.saving.is_saving(key) {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new("Saving…").color(t.muted));
        } else if let Some(rule) = self.field_error(key) {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(rule).color(t.red));
        }
    }
}

pub struct Settings<'a> {
    pub state: &'a mut SettingsState,
    pub folds: &'a mut Folds,
    pub tabs: crate::keys::TabNames,
    pub chat_tabs: ChatTabSide,
}

impl Settings<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Vec<SettingsAsk> {
        if !Section::visible().contains(&self.state.section) {
            self.state.section = Section::General;
        }
        let mut asks = Vec::new();
        if !self.state.started && self.state.accounts.is_none() {
            self.state.started = true;
            asks.push(SettingsAsk::Read);
        }
        let t = theme::tokens(ui.ctx());
        let avail = ui.available_width().max(0.0);
        if let Some(switch) = Ask::show(ui.ctx(), &mut self.state.turning_on) {
            asks.push(SettingsAsk::TurnOn(switch));
        }
        if let Some(mark) = UndoDialog::show(ui.ctx(), &mut self.state.tools.undo) {
            asks.push(SettingsAsk::Tool(Box::new(ToolAsk::UndoNow(mark))));
        }
        if let Some(keep) = UninstallDialog::show(ui.ctx(), &mut self.state.tools.uninstall) {
            asks.push(SettingsAsk::Tool(Box::new(ToolAsk::Uninstall { keep })));
        }
        let page_frame = Frame::new().fill(t.bg).inner_margin(theme::PANE_PAD);
        if avail < theme::SETTINGS_NARROW {
            CentralPanel::default().frame(page_frame).show(ui, |ui| {
                if self.state.narrow == NarrowView::Section {
                    self.page(ui, &mut asks, true);
                } else {
                    self.narrow_index(ui, &mut asks);
                }
            });
            return asks;
        }
        let index_max = theme::INDEX_MAX.min(avail * theme::INDEX_MAX_SHARE);
        let index_min = theme::INDEX_MIN.min(index_max);
        let index_default = theme::INDEX_WIDTH.clamp(index_min, index_max);
        let index_frame = Frame::new().fill(t.side).inner_margin(theme::PANE_PAD);
        Panel::left("settings_index")
            .resizable(true)
            .default_size(index_default)
            .size_range(index_min..=index_max)
            .frame(index_frame)
            .show(ui, |ui| asks.extend(self.index(ui)));

        CentralPanel::default()
            .frame(page_frame)
            .show(ui, |ui| self.page(ui, &mut asks, false));
        asks
    }

    fn surrender_focus(ui: &Ui) {
        if let Some(id) = ui.ctx().memory(eframe::egui::Memory::focused) {
            ui.ctx().memory_mut(|m| m.surrender_focus(id));
        }
    }

    fn section_name(&self, section: Section) -> (String, Option<usize>) {
        let hits = self.hits(section);
        let name = match hits {
            Some(hits) => format!("{} · {hits}", section.label()),
            None => section.label().to_string(),
        };
        (name, hits)
    }

    fn hits(&self, section: Section) -> Option<usize> {
        let query = self.state.find.trim().to_ascii_lowercase();
        if query.is_empty() {
            return None;
        }
        if section == Section::Accounts {
            return Some(self.account_hits(&query));
        }
        if section == Section::Shortcuts {
            return Some(self.shortcut_hits(&query));
        }
        let key = section.table_key()?;
        let fields = self.state.fields.answer.as_ref()?;
        let looks = if section == Section::General {
            LookRow::found(&self.state.find).count()
        } else {
            0
        };
        Some(fields.section(key).len() + looks)
    }

    fn matches_query(haystack: &str, query: &str) -> bool {
        let lower = haystack.to_ascii_lowercase();
        query.split_whitespace().all(|word| lower.contains(word))
    }

    fn account_hits(&self, query: &str) -> usize {
        let mut entries = vec!["GitHub sign-in token repo access".to_string()];
        if cfg!(feature = "plus") {
            entries.push("Jira site email api token sign-in".to_string());
        }
        if let Some(accounts) = &self.state.accounts {
            for row in &accounts.github.hosts {
                entries.push(format!("GitHub {}", row.effective_host()));
            }
        }
        let count = entries
            .iter()
            .filter(|entry| Self::matches_query(entry, query))
            .count();
        if count > 0 {
            return count;
        }
        let meta = format!(
            "{} {} {}",
            Section::Accounts.label(),
            Section::Accounts.about(),
            Section::Accounts.search_words()
        );
        usize::from(Self::matches_query(&meta, query))
    }

    fn shortcut_hits(&self, query: &str) -> usize {
        let count = self
            .state
            .keys
            .table
            .acts()
            .filter(|act| Self::matches_query(&act.label(&self.tabs), query))
            .count();
        if count > 0 {
            return count;
        }
        let meta = format!(
            "{} {}",
            Section::Shortcuts.label(),
            Section::Shortcuts.about()
        );
        usize::from(Self::matches_query(&meta, query))
    }

    fn index(&mut self, ui: &mut Ui) -> Option<SettingsAsk> {
        let mut ask = None;
        let foot = theme::ROW + theme::SECTION_BREAK;
        ScrollArea::vertical()
            .id_salt("settings_index_scroll")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - foot).max(theme::ROW))
            .show(ui, |ui| {
                for &section in Section::visible() {
                    let active = self.state.section == section;
                    let (name, hits) = self.section_name(section);
                    let name = if hits == Some(0) {
                        RichText::new(name).color(theme::tokens(ui.ctx()).muted)
                    } else {
                        RichText::new(name)
                    }
                    .text_style(eframe::egui::TextStyle::Body);
                    if widgets::picked_line(ui, active, name).clicked()
                        && self.state.section != section
                    {
                        Self::surrender_focus(ui);
                        self.state.section = section;
                        self.state.narrow = NarrowView::Section;
                    }
                    ui.add_space(theme::ROW_GAP);
                }
            });
        ui.separator();
        if widgets::stop_link(ui, "Uninstall PR Watch").clicked() {
            ask = Some(SettingsAsk::Tool(Box::new(ToolAsk::UninstallAsk)));
        }
        ask
    }

    fn narrow_index(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        self.find_field(ui, asks);
        let foot = theme::ROW + theme::SECTION_BREAK;
        ScrollArea::vertical()
            .id_salt("settings_narrow_index_scroll")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - foot).max(theme::ROW))
            .show(ui, |ui| {
                for &section in Section::visible() {
                    if self.narrow_row(ui, section) {
                        Self::surrender_focus(ui);
                        self.state.section = section;
                        self.state.narrow = NarrowView::Section;
                    }
                    ui.add_space(theme::ROW_GAP);
                }
            });
        ui.separator();
        if widgets::stop_link(ui, "Uninstall PR Watch").clicked() {
            asks.push(SettingsAsk::Tool(Box::new(ToolAsk::UninstallAsk)));
        }
    }

    fn narrow_row(&self, ui: &mut Ui, section: Section) -> bool {
        let t = theme::tokens(ui.ctx());
        let (name, hits) = self.section_name(section);
        let title_colour = if hits == Some(0) { t.muted } else { t.text };
        let id = ui.make_persistent_id(("settings_narrow_row", section as usize));
        let slot = ui.painter().add(egui::Shape::Noop);
        let inner = Frame::new()
            .inner_margin(egui::Margin::symmetric(
                theme::PAD_MARGIN,
                theme::ROW_MARGIN,
            ))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(0.0));
                ui.label(
                    RichText::new(name.as_str())
                        .text_style(eframe::egui::TextStyle::Body)
                        .color(title_colour),
                );
                ui.label(RichText::new(section.about()).color(t.muted));
            });
        let rect = inner.response.rect;
        let hit = ui
            .interact(rect, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        hit.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, name.as_str())
        });
        if hit.hovered() {
            ui.painter().set(
                slot,
                egui::Shape::rect_filled(rect, theme::corner(), t.hover),
            );
        }
        hit.clicked()
    }

    fn page(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>, narrow: bool) {
        let t = theme::tokens(ui.ctx());
        if narrow {
            if widgets::back_link(ui, "Settings").clicked() {
                Self::surrender_focus(ui);
                self.state.narrow = NarrowView::List;
            }
            ui.add_space(theme::ROW_GAP);
        }
        self.find_field(ui, asks);
        LongList::area()
            .id_salt((
                "settings_page_scroll",
                self.state.section,
                self.state.repos_tab,
                self.state.fields.found(),
            ))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.state.ensured.insert(self.state.section) {
                    asks.push(SettingsAsk::Show(self.state.section));
                }
                ui.label(
                    RichText::new(self.state.section.label())
                        .font(theme::semibold(theme::PAGE_TITLE))
                        .color(t.text),
                );
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(self.state.section.about()).color(t.muted));
                ui.add_space(theme::SECTION_BREAK);

                let needs_accounts = self.state.section.needs_accounts();
                let (unread, failed) = if self.state.section == Section::General {
                    (false, None)
                } else if self.state.section.table_key().is_some() {
                    (
                        self.state.fields.answer.is_none(),
                        self.state.fields.failed.as_ref(),
                    )
                } else {
                    (
                        needs_accounts && self.state.accounts.is_none(),
                        self.state.read_failed.as_ref(),
                    )
                };
                if unread {
                    Self::unread(ui, failed, asks);
                    return;
                }

                if let Some(why) = self.state.read_failed.as_ref().filter(|_| needs_accounts) {
                    ui.label(RichText::new(why.as_str()).color(t.red));
                    ui.add_space(theme::SECTION_GAP);
                }

                match self.state.section {
                    Section::Accounts => self.accounts_page(ui, asks),
                    Section::Shortcuts => KeysSection {
                        settings: self.state,
                        tabs: self.tabs,
                    }
                    .ui(ui, asks),
                    Section::General => {
                        if !self.general_page(ui, asks) {
                            return;
                        }
                    }
                    table => {
                        FieldsSection {
                            settings: self.state,
                            folds: self.folds,
                            key: table.table_key().unwrap_or_default(),
                        }
                        .ui(ui, asks);
                    }
                }
                ui.add_space(theme::SECTION_BREAK);
                if widgets::link(ui, "Undo last save", false)
                    .on_hover_text(
                        "Lists what the last save changed, then asks before putting it back",
                    )
                    .clicked()
                {
                    asks.push(SettingsAsk::Tool(Box::new(ToolAsk::Undo)));
                }
            });
    }

    fn account_head(ui: &mut Ui, name: &str) {
        let t = theme::tokens(ui.ctx());
        ui.label(
            RichText::new(name)
                .font(theme::semibold(theme::HEADING))
                .color(t.text),
        );
        ui.add_space(theme::ROW_GAP);
    }

    fn accounts_page(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        self.github(ui, asks);
        if cfg!(feature = "plus") {
            ui.add_space(theme::SECTION_BREAK);
            ui.separator();
            ui.add_space(theme::ROW_GAP);
            Self::account_head(ui, "Jira");
            JiraSection {
                settings: self.state,
            }
            .ui(ui, asks);
        }
    }

    fn general_page(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) -> bool {
        let finding = !self.state.find.trim().is_empty();
        let looks: Vec<LookRow> = LookRow::found(&self.state.find).collect();
        if !looks.is_empty() {
            AppearanceSection {
                settings: self.state,
                chat_tabs: self.chat_tabs,
            }
            .ui(ui, &looks, asks);
        }
        if self.state.fields.answer.is_none() {
            ui.add_space(theme::ROW_GAP);
            Self::unread(ui, self.state.fields.failed.as_ref(), asks);
            return false;
        }
        let fields = self.state.fields.answer.as_ref();
        if !looks.is_empty() {
            if fields.is_some_and(|fields| fields.section("general").is_empty()) {
                return true;
            }
            ui.add_space(theme::SECTION_BREAK);
            ui.separator();
            ui.add_space(theme::SECTION_BREAK);
        }
        FieldsSection {
            settings: self.state,
            folds: self.folds,
            key: "general",
        }
        .ui(ui, asks);
        if !finding {
            ui.add_space(theme::SECTION_BREAK);
            if self.state.update_check.ui(ui) {
                asks.push(SettingsAsk::CheckUpdates);
            }
        }
        true
    }

    fn find_field(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let mut find = self.state.find.clone();
        let mut cleared = false;
        let changed = ui
            .horizontal(|ui| {
                ui.set_min_height(theme::ICON_BUTTON.y);
                let clear_w = if find.is_empty() {
                    0.0
                } else {
                    theme::ICON_BUTTON.x + ui.spacing().item_spacing.x
                };
                let width =
                    (ui.available_width() - clear_w).clamp(theme::NO_GAP, theme::KIT_PREVIEW_MIN);
                let res = ui.add(
                    prw_ui::controls::field(&mut find)
                        .hint_text("Search settings")
                        .desired_width(width),
                );
                res.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::accesskit::Role::SearchInput,
                        true,
                        "Search settings",
                    )
                });
                if (res.has_focus() || res.lost_focus())
                    && !find.is_empty()
                    && ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    find.clear();
                    cleared = true;
                }
                if !find.is_empty()
                    && widgets::icon_button(ui, Icon::Cross, "Clear search", false).clicked()
                {
                    find.clear();
                    cleared = true;
                }
                res.changed()
            })
            .inner;
        if changed || cleared {
            asks.push(SettingsAsk::Find(find));
        }
        ui.add_space(theme::SECTION_GAP);
    }

    fn github(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let Some(hosts) = self.state.accounts.as_ref().map(|a| a.github.hosts.clone()) else {
            return;
        };
        Self::account_head(ui, "GitHub");

        for (index, row) in hosts.iter().enumerate() {
            if index > 0 {
                ui.add_space(theme::SECTION_BREAK);
            }
            let host = row.effective_host();
            let login = row.login();
            let (dot, words, ink) = match login {
                HostLogin::NoAnswer => {
                    (t.muted, format!("Unknown: {host} does not answer"), t.muted)
                }
                HostLogin::NoToken | HostLogin::Failed(_) => {
                    (t.red, format!("{host}: Not signed in"), t.text)
                }
                HostLogin::SignedIn(name) => {
                    (t.green, format!("Signed in as {name} on {host}"), t.text)
                }
            };
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, dot, true);
                ui.label(RichText::new(words).color(ink));
            });
            if let HostLogin::Failed(why) = login {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(why).color(t.red));
            }
            ui.add_space(theme::SECTION_BREAK);
            if let Some((host, token)) = (TokenRow {
                host,
                page: &row.token_page,
                place: row.token_place,
                main: false,
                tokens: &mut self.state.github_tokens,
            })
            .ui(ui)
            {
                asks.push(SettingsAsk::SaveGithubToken { host, token });
            }
        }

        ui.add_space(theme::SECTION_BREAK);
        let checking = self.state.checking_access.is_some() || self.state.after_save.check;
        let check_btn = ui.add_enabled(
            !checking,
            controls::button_face(
                Icon::Check.image(theme::ICON),
                "Check GitHub access",
                Kind::Plain,
                t,
            ),
        );
        if check_btn.clicked() {
            asks.push(SettingsAsk::CheckAccess);
        }
        ui.add_space(theme::ROW_GAP);
        ui.label(
            RichText::new("Asks GitHub who you are and whether each repo reads.").color(t.muted),
        );
        if checking {
            ui.add_space(theme::ROW_GAP);
            Self::busy(ui, "Checking GitHub access…");
        } else if let Some(why) = &self.state.access_failed {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(why.as_str()).color(t.red));
        } else if let Some(access) = &self.state.access {
            if !access.message.is_empty() {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(access.message.as_str()).color(t.green));
            }
            for line in &access.lines {
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(line.as_str()).color(t.red));
            }
        }
    }

    pub(crate) fn text_field(
        state: &mut SettingsState,
        ui: &mut Ui,
        key: &str,
        name: &str,
        saved: &str,
        hint: &str,
        help: &str,
    ) -> Option<SettingsAsk> {
        let row = SettingRow::field(name, help).show(
            ui,
            |_| {},
            |ui, label, _| {
                let width = theme::KIT_PREVIEW_MIN.min(ui.available_width());
                state.edit(ui, key, saved, hint, label, width)
            },
        );
        state.status(ui, key);
        row.control
    }

    fn unread(ui: &mut Ui, failed: Option<&String>, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let Some(why) = failed else {
            Self::busy(ui, "Reading settings…");
            return;
        };
        ui.label(RichText::new(why.as_str()).color(t.red));
        ui.add_space(theme::ROW_GAP);
        if controls::plain_button(ui, Icon::Refresh.image(theme::ICON), "Retry", Kind::Plain)
            .clicked()
        {
            asks.push(SettingsAsk::Read);
        }
    }

    pub(crate) fn busy(ui: &mut Ui, words: &str) {
        let t = theme::tokens(ui.ctx());
        ui.horizontal(|ui| {
            Spin::spinner(ui, theme::SPINNER_SMALL, t.muted);
            ui.label(RichText::new(words).color(t.muted));
        });
    }
}
