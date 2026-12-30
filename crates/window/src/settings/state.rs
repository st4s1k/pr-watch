use super::section::{NarrowView, ReposTab, Section, SettingsAsk};
use crate::accounts::{Access, Accounts};
use crate::appearance::AppearanceState;
use crate::ask::Ask;
use crate::autopick::AutoPickState;
use crate::fields::{FieldPart, FieldsState};
use crate::jirasettings::JiraState;
use crate::keysettings::KeysState;
use crate::prw::Prw;
use crate::reading::Reading;
use crate::savequeue::SaveQueue;
use crate::selfacting::SelfActing;
use crate::slacksettings::SlackState;
use crate::tokenrow::GithubTokens;
use crate::toolparts;
use crate::tools::Tools;
use crate::updatecheck::UpdateCheck;
use eframe::egui::{self, RichText, Ui};
use prw_ui::theme;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::Receiver;

pub const SIGN_IN_EVERY: f64 = 1.0;

#[derive(Default)]
pub(super) struct AfterSave {
    pub(super) sign_in: Option<String>,
    pub(super) check: bool,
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
    pub slack: SlackState,
    pub github_tokens: GithubTokens,
    pub keys: KeysState,
    pub appearance: AppearanceState,
    pub update_check: UpdateCheck,
    pub fields: FieldsState,
    pub tools: Tools,
    pub auto_pick: AutoPickState,
    pub find: String,
    pub(super) turning_on: Option<Ask<SelfActing>>,
    pub(super) ensured: BTreeSet<Section>,
    editing: BTreeSet<String>,
    focused: BTreeSet<String>,
    pub(super) started: bool,
    pub(crate) shown: crate::shown::Shown,
    read_at: Option<f64>,
    reread: bool,
    reading: Option<Receiver<Result<Accounts, String>>>,
    saving: SaveQueue<String>,
    pub(crate) sign_in_starting: BTreeMap<String, Receiver<Result<String, String>>>,
    pub(crate) sign_in_sending: BTreeMap<String, Receiver<Result<String, String>>>,
    pub(crate) sign_in_cancelling: BTreeMap<String, Receiver<Result<String, String>>>,
    pub(super) after_save: AfterSave,
    pub(crate) sign_in_failed: BTreeMap<String, String>,
    pub(crate) sign_in_codes: BTreeMap<String, String>,
    pub(super) checking_access: Option<Receiver<Result<Access, String>>>,
    pub(super) access_failed: Option<String>,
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
            SettingsAsk::TestSlack { token } => {
                self.slack.start_test(token, prw);
            }
            SettingsAsk::SaveSlackToken { token } => {
                self.slack.start_save(token, prw);
            }
            SettingsAsk::StartSlackPkce { client_id } => {
                self.slack.start_pkce(client_id, prw);
            }
            SettingsAsk::CancelSlackPkce => {
                self.slack.cancel_pkce(prw);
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
        if self.slack.poll(self.accounts.as_mut()) {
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
            || self.after_save.sign_in.is_some()
            || self.slack.is_pkce_busy();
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
                || a.slack.pkce.running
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

    pub(crate) fn saved_value(&self, key: &str) -> Cow<'_, str> {
        if let Some(accounts) = &self.accounts {
            match key {
                "jira_site" => return Cow::Borrowed(&accounts.jira.site),
                "jira_team" => return Cow::Borrowed(&accounts.jira.team),
                "slack.client_id" => return Cow::Borrowed(&accounts.slack.client_id),
                "slack.channels" => return Cow::Owned(accounts.slack.channels.join(", ")),
                "slack.interval" => {
                    return Cow::Owned(accounts.slack.interval.max(60).to_string());
                }
                _ => {}
            }
        }
        if let Some(value) = self.fields.value(key) {
            return Cow::Borrowed(value);
        }
        Cow::Borrowed("")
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
            "slack.on" => accounts.slack.on = value == "true",
            "slack.client_id" => accounts.slack.client_id = value,
            "slack.interval" => {
                if let Ok(secs) = value.trim().parse::<u64>() {
                    accounts.slack.interval = secs.max(60);
                }
            }
            "slack.channels" => {
                accounts.slack.channels = value
                    .split([',', '\n'])
                    .map(str::trim)
                    .map(|entry| entry.strip_prefix('#').unwrap_or(entry).trim())
                    .filter(|entry| !entry.is_empty())
                    .map(String::from)
                    .collect();
            }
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
