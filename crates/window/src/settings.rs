// Settings in the egui window: a left index of sections (GitHub, Jira, Credentials and Keys) and the section's fields on
// the right. Every field shows its default as a grey hint, and saves on Enter or when focus leaves it with a changed value.
// `prw` checks and saves through `Apply::set`; the pane keeps only the in-flight receivers, the unsaved drafts and
// any refusal rules.
use crate::accounts::{Access, Accounts};
use crate::appearance::{Appearance, AppearanceSection, AppearanceState};
use crate::fields::FieldsState;
use crate::fieldssection::FieldsSection;
use crate::folds::Folds;
use crate::jirasettings::{JiraSection, JiraState};
use crate::keysettings::{KeysSection, KeysState};
use crate::prw::Prw;
use crate::tools::{ToolAsk, Tools};
use crate::undodialog::UndoDialog;
use crate::uninstalldialog::UninstallDialog;
use crate::updatecheck::UpdateCheck;
use eframe::egui::{self, CentralPanel, Frame, Panel, RichText, ScrollArea, TextEdit, Ui};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, TryRecvError};

/// How often the pane reads `/api/settings` while a GitHub device sign-in runs, in seconds.
pub const SIGN_IN_EVERY: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    #[default]
    Github,
    Jira,
    Credentials,
    Keys,
    General,
    Checking,
    Automation,
    Reviews,
    MyPrs,
    Tickets,
    ReposRules,
    Updates,
    Claude,
    Phone,
    Advanced,
    Appearance,
}

impl Section {
    /// In the order of the page's Settings, GitHub, Jira, Credentials and Keys among them
    pub const ALL: [Section; 16] = [
        Section::General,
        Section::Github,
        Section::Checking,
        Section::Automation,
        Section::Reviews,
        Section::MyPrs,
        Section::Tickets,
        Section::ReposRules,
        Section::Jira,
        Section::Updates,
        Section::Claude,
        Section::Phone,
        Section::Advanced,
        Section::Credentials,
        Section::Keys,
        Section::Appearance,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Github => "GitHub",
            Section::Jira => "Jira",
            Section::Credentials => "Credentials",
            Section::Keys => "Keys",
            Section::General => "General",
            Section::Checking => "Checking",
            Section::Automation => "Automation",
            Section::Reviews => "Reviews",
            Section::MyPrs => "My PRs",
            Section::Tickets => "Tickets",
            Section::Updates => "Updates",
            Section::Advanced => "Advanced",
            Section::Appearance => "Appearance",
            Section::ReposRules => "Repos & rules",
            Section::Claude => "Claude Code",
            Section::Phone => "Phone",
        }
    }

    /// The key of the section in `GET /api/settings/fields`, for a section that draws its settings from there
    pub fn table_key(self) -> Option<&'static str> {
        match self {
            Section::General => Some("general"),
            Section::Checking => Some("checking"),
            Section::Automation => Some("automation"),
            Section::Reviews => Some("reviews"),
            Section::MyPrs => Some("mine"),
            Section::Tickets => Some("tickets"),
            Section::Updates => Some("updates"),
            Section::Advanced => Some("advanced"),
            Section::ReposRules => Some("repos"),
            Section::Claude => Some("claude"),
            Section::Phone => Some("phone"),
            Section::Github
            | Section::Jira
            | Section::Credentials
            | Section::Keys
            | Section::Appearance => None,
        }
    }

    /// Whether the section draws what `GET /api/settings` gives; Keys has its own read, the rest read their fields
    fn needs_accounts(self) -> bool {
        matches!(self, Section::Github | Section::Jira | Section::Credentials)
    }

    pub fn about(self) -> &'static str {
        match self {
            Section::Github => {
                "Your GitHub host and login, and whether PR Watch can read each repo."
            }
            Section::Jira => "Your Jira site, API token, and team for My tickets.",
            Section::Credentials => "The logins PR Watch uses beside GitHub and Jira.",
            Section::Keys => "Every action of the window and its key.",
            Section::Appearance => "Dark, light or the system's look, and the theme of each.",
            Section::General => {
                "Your dashboard's name, and how long merged PRs and logs stay."
            }
            Section::Checking => "How often PR Watch looks at GitHub, and when it tells you.",
            Section::Automation => {
                "What PR Watch does by itself, in the order it happens. Turn off a step to do it by hand."
            }
            Section::Reviews => {
                "What a review may do, its limits, and the model per kind of session. Automation turns reviews on and off."
            }
            Section::MyPrs => {
                "How Auto-merge merges your PRs. The switches for your PRs are in Automation."
            }
            Section::Tickets => {
                "The Jira moves, testing statuses and how many sessions work at once. The ticket switches are in Automation."
            }
            Section::ReposRules => {
                "The repos you watch, the rules for how their PRs are reviewed, your groups, and the repos reviews read for decisions and contracts."
            }
            Section::Claude => {
                "The skills Claude works with, what a session you open yourself gets, and your instructions for PR Watch's sessions on your tickets."
            }
            Section::Phone => "Your PRs and their buttons on your phone, on the same Wi-Fi.",
            Section::Updates => "How new releases of PR Watch come in.",
            Section::Advanced => {
                "For a copy of PR Watch run from a git clone. Nobody needs it day to day."
            }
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
    SignIn,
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
    /// Keeps the whole set of changed keys: action name to key text, `""` for no key
    KeepKeys(BTreeMap<String, String>),
    /// Keeps the look: the mode and the theme of each side
    KeepLook(Appearance),
    /// A tool of a section asks (Repos & rules, Claude Code, the Jira statuses, the phone, Undo last save).
    Tool(ToolAsk),
    /// The section is on screen: its tools read what they show, once.
    Show(Section),
    /// Check for updates, under the Updates section.
    CheckUpdates,
    /// The Search settings text changed: the fields read again with it.
    Find(String),
}

#[derive(Default)]
pub struct SettingsState {
    pub section: Section,
    pub accounts: Option<Accounts>,
    pub read_failed: Option<String>,
    pub drafts: BTreeMap<String, String>,
    pub refusals: BTreeMap<String, String>,
    pub access: Option<Access>,
    pub jira: JiraState,
    pub keys: KeysState,
    pub appearance: AppearanceState,
    pub update_check: UpdateCheck,
    pub fields: FieldsState,
    pub tools: Tools,
    /// The Search settings text.
    pub find: String,
    /// The sections whose tools were asked to read.
    ensured: BTreeSet<Section>,
    editing: BTreeSet<String>,
    focused: BTreeSet<String>,
    started: bool,
    read_at: Option<f64>,
    reread: bool,
    reading: Option<Receiver<Result<Accounts, String>>>,
    saving: Vec<(String, Receiver<Result<String, String>>)>,
    signing_in: Option<Receiver<Result<String, String>>>,
    sign_in_after_save: bool,
    sign_in_failed: Option<String>,
    checking_access: Option<Receiver<Result<Access, String>>>,
    check_after_save: bool,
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
            SettingsAsk::Set { key, value } => {
                if self.saving.iter().any(|(k, _)| *k == key) {
                    return;
                }
                self.clear_field_error(&key);
                self.drafts.insert(key.clone(), value.clone());
                self.saving.push((key.clone(), prw.set_setting(key, value)));
            }
            SettingsAsk::SignIn => {
                if self.signing_in.is_some() || self.sign_in_after_save {
                    return;
                }
                self.sign_in_failed = None;
                if !self.saving.is_empty() {
                    self.sign_in_after_save = true;
                    return;
                }
                self.signing_in = Some(prw.sign_in());
            }
            SettingsAsk::CheckAccess => {
                if self.checking_access.is_some() || self.check_after_save {
                    return;
                }
                self.access_failed = None;
                if !self.saving.is_empty() {
                    self.check_after_save = true;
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
            SettingsAsk::KeepKeys(kept) => self.keys.keep(kept, prw),
            SettingsAsk::KeepLook(look) => self.appearance.keep(look, prw),
            SettingsAsk::CheckUpdates => self.update_check.press(prw),
            SettingsAsk::Tool(ask) => self.tools.send(ask, prw),
            SettingsAsk::Show(section) => self.tools.ensure(section, prw),
            SettingsAsk::Find(find) => {
                self.find = find;
                self.fields.read_found(self.find.clone(), prw);
            }
        }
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

    /// Polls in-flight requests; returns true when fresh `Accounts` landed.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64) -> bool {
        let mut reread = false;
        let mut saving = Vec::with_capacity(self.saving.len());
        for (key, rx) in std::mem::take(&mut self.saving) {
            match rx.try_recv() {
                Ok(Ok(_)) => {
                    if let Some(value) = self.drafts.remove(&key) {
                        self.set_saved_value(&key, value);
                    }
                    self.clear_field_error(&key);
                    reread = true;
                }
                Ok(Err(why)) => {
                    if self.fields.is_chosen(&key) {
                        self.drafts.remove(&key);
                    }
                    self.refusals.insert(key, why);
                    self.sign_in_after_save = false;
                    self.check_after_save = false;
                }
                Err(TryRecvError::Empty) => saving.push((key, rx)),
                Err(TryRecvError::Disconnected) => {
                    self.refusals
                        .insert(key, "Saving ended without an answer".into());
                    self.sign_in_after_save = false;
                    self.check_after_save = false;
                }
            }
        }
        self.saving = saving;

        if self.saving.is_empty() {
            if std::mem::take(&mut self.sign_in_after_save) && self.signing_in.is_none() {
                self.sign_in_failed = None;
                self.signing_in = Some(prw.sign_in());
            }
            if std::mem::take(&mut self.check_after_save) && self.checking_access.is_none() {
                self.access_failed = None;
                self.checking_access = Some(prw.check_access());
            }
        }

        if let Some(rx) = &self.signing_in {
            match rx.try_recv() {
                Ok(Ok(_)) => {
                    self.signing_in = None;
                    reread = true;
                }
                Ok(Err(why)) => {
                    self.sign_in_failed = Some(why);
                    self.signing_in = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.sign_in_failed = Some("Sign-in ended without an answer".into());
                    self.signing_in = None;
                }
            }
        }

        if let Some(rx) = &self.checking_access {
            match rx.try_recv() {
                Ok(Ok(access)) => {
                    self.access = Some(access);
                    self.access_failed = None;
                    self.checking_access = None;
                }
                Ok(Err(why)) => {
                    self.access_failed = Some(why);
                    self.checking_access = None;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.access_failed =
                        Some("Checking GitHub access ended without an answer".into());
                    self.checking_access = None;
                }
            }
        }

        if self.jira.poll(self.accounts.as_mut()) {
            reread = true;
        }
        self.keys.poll();
        self.appearance.poll();
        self.update_check.poll();
        self.fields.poll(prw);
        let polled = self.tools.poll(prw, now, self.section);
        if polled.fields {
            self.fields.read(prw);
        }
        if polled.undone {
            reread = true;
        }

        if reread {
            self.fields.read(prw);
            self.read_fresh(prw);
        }

        let mut landed = false;
        if let Some(rx) = &self.reading {
            match rx.try_recv() {
                Ok(Ok(accounts)) => {
                    self.accounts = Some(accounts);
                    self.read_failed = None;
                    self.read_at = Some(now);
                    self.reading = None;
                    landed = true;
                }
                Ok(Err(why)) => {
                    self.read_failed = Some(why);
                    self.read_at = Some(now);
                    self.reading = None;
                }
                Err(TryRecvError::Empty) => return false,
                Err(TryRecvError::Disconnected) => {
                    self.read_failed = Some("Reading settings ended without an answer".into());
                    self.read_at = Some(now);
                    self.reading = None;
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

    pub fn has_pending(&self) -> bool {
        self.reading.is_some()
            || !self.saving.is_empty()
            || self.signing_in.is_some()
            || self.checking_access.is_some()
            || self.sign_in_after_save
            || self.check_after_save
            || self.jira.is_busy()
            || self.keys.is_busy()
            || self.appearance.is_busy()
            || self.update_check.is_busy()
            || self.fields.is_busy()
            || self.tools.has_pending()
    }

    pub fn sign_in_running(&self) -> bool {
        self.accounts
            .as_ref()
            .and_then(|a| a.github.sign_in.as_ref())
            .is_some_and(|s| !s.done)
    }

    pub fn next_sign_in_wait(&self, now: f64) -> Option<f64> {
        if !self.sign_in_running() {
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
        asks.sort_by_key(|ask| !matches!(ask, SettingsAsk::Set { .. }));
    }

    fn saved_value(&self, key: &str) -> &str {
        if let Some(value) = self.fields.value(key) {
            return value;
        }
        let Some(accounts) = &self.accounts else {
            return "";
        };
        match key {
            "github_host" => &accounts.github.host,
            "me" => &accounts.github.me,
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
            "github_host" => accounts.github.host = value,
            "me" => accounts.github.me = value,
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
        if self.saving.iter().any(|(k, _)| k == key) {
            return None;
        }
        let text = self.drafts.get(key)?.clone();
        let trimmed = text.trim().to_string();
        if trimmed != self.saved_value(key).trim() {
            self.drafts.insert(key.into(), trimmed.clone());
            Some(SettingsAsk::Set {
                key: key.into(),
                value: trimmed,
            })
        } else {
            self.drafts.remove(key);
            self.refusals.remove(key);
            None
        }
    }

    /// The text box of `key`, `width` wide, named by `label`: what is typed (else `saved`) with `hint` while it is empty.
    /// It is saved when Enter or a click elsewhere leaves it with a changed value; the ask comes back.
    pub(crate) fn edit(
        &mut self,
        ui: &mut Ui,
        key: &str,
        saved: &str,
        hint: &str,
        label: egui::Id,
        width: f32,
    ) -> Option<SettingsAsk> {
        let saving = self.saving.iter().any(|(k, _)| k == key);
        let mut text = self
            .drafts
            .get(key)
            .cloned()
            .unwrap_or_else(|| saved.to_string());
        let field = TextEdit::singleline(&mut text)
            .hint_text(hint)
            .desired_width(width);
        let res = ui.add_enabled(!saving, field).labelled_by(label);
        let mut ask = None;
        if res.changed() {
            self.drafts.insert(key.into(), text);
            self.clear_field_error(key);
        }
        if (res.has_focus() && self.field_error(key).is_none()) || res.changed() {
            self.editing.insert(key.into());
        }
        if res.has_focus() && !res.lost_focus() {
            self.focused.insert(key.into());
        }
        if !saving && (res.lost_focus() || !res.has_focus()) {
            ask = self.flush_field(key);
        }
        ask
    }

    /// Under a field: "Saving…" while its save runs, or in red the rule its last save broke.
    pub(crate) fn status(&self, ui: &mut Ui, key: &str) {
        let t = theme::tokens(ui.ctx());
        if self.saving.iter().any(|(k, _)| k == key) {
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
}

impl Settings<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Vec<SettingsAsk> {
        crate::profile_fn!();
        let mut asks = Vec::new();
        if !self.state.started && self.state.accounts.is_none() {
            self.state.started = true;
            asks.push(SettingsAsk::Read);
        }
        let t = theme::tokens(ui.ctx());
        let avail = ui.available_width().max(0.0);
        let index_max = theme::INDEX_MAX.min(avail * theme::INDEX_MAX_SHARE);
        let index_min = theme::INDEX_MIN.min(index_max);
        let index_default = theme::INDEX_WIDTH.clamp(index_min, index_max);
        if let Some(mark) = UndoDialog::show(ui.ctx(), &mut self.state.tools.undo) {
            asks.push(SettingsAsk::Tool(ToolAsk::UndoNow(mark)));
        }
        if let Some(keep) = UninstallDialog::show(ui.ctx(), &mut self.state.tools.uninstall) {
            asks.push(SettingsAsk::Tool(ToolAsk::Uninstall { keep }));
        }
        let index_frame = Frame::new().fill(t.side).inner_margin(theme::KIT_MARGIN);
        Panel::left("settings_index")
            .resizable(true)
            .default_size(index_default)
            .size_range(index_min..=index_max)
            .frame(index_frame)
            .show(ui, |ui| asks.extend(self.index(ui)));

        let page_frame = Frame::new().fill(t.bg).inner_margin(theme::KIT_MARGIN);
        CentralPanel::default()
            .frame(page_frame)
            .show(ui, |ui| self.page(ui, &mut asks));
        asks
    }

    /// How many settings of the section Search keeps, while a search is on and the section is one `prw` lists (GitHub, Jira,
    /// Credentials and Keys have a screen of their own and no count).
    fn hits(&self, section: Section) -> Option<usize> {
        let key = section
            .table_key()
            .filter(|_| !self.state.find.trim().is_empty())?;
        let fields = self.state.fields.answer.as_ref()?;
        Some(fields.section(key).len())
    }

    /// The sections, and under them Uninstall PR Watch, which asks first.
    fn index(&mut self, ui: &mut Ui) -> Option<SettingsAsk> {
        let mut ask = None;
        // the sections scroll above Uninstall, which stays in view
        let foot = theme::ROW + theme::KIT_SECTION_GAP;
        ScrollArea::vertical()
            .id_salt("settings_index_scroll")
            .auto_shrink([false, false])
            .max_height((ui.available_height() - foot).max(theme::ROW))
            .show(ui, |ui| {
                for section in Section::ALL {
                    let active = self.state.section == section;
                    let hits = self.hits(section);
                    let name = match hits {
                        Some(hits) => format!("{} · {hits}", section.label()),
                        None => section.label().to_string(),
                    };
                    let name = if hits == Some(0) {
                        RichText::new(name).color(theme::tokens(ui.ctx()).dim)
                    } else {
                        RichText::new(name)
                    };
                    if ui.selectable_label(active, name).clicked() && self.state.section != section
                    {
                        if let Some(id) = ui.ctx().memory(|m| m.focused()) {
                            ui.ctx().memory_mut(|m| m.surrender_focus(id));
                        }
                        self.state.section = section;
                    }
                    ui.add_space(theme::KIT_ROW_GAP);
                }
            });
        ui.separator();
        if widgets::stop_link(ui, "Uninstall PR Watch").clicked() {
            ask = Some(SettingsAsk::Tool(ToolAsk::UninstallAsk));
        }
        ask
    }

    fn page(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        ScrollArea::vertical()
            .id_salt("settings_page_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.state.ensured.insert(self.state.section) {
                    asks.push(SettingsAsk::Show(self.state.section));
                }
                self.find_field(ui, asks);
                ui.label(
                    RichText::new(self.state.section.label())
                        .font(theme::semibold(theme::TITLE))
                        .color(t.text),
                );
                ui.add_space(theme::ROW_GAP);
                ui.label(RichText::new(self.state.section.about()).color(t.muted));
                ui.add_space(theme::KIT_SECTION_GAP);

                let needs_accounts = self.state.section.needs_accounts();
                let (unread, failed) = if self.state.section.table_key().is_some() {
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
                    if let Some(why) = failed {
                        ui.label(RichText::new(why.as_str()).color(t.red));
                        ui.add_space(theme::ROW_GAP);
                        if controls::plain_button(
                            ui,
                            Icon::Refresh.image(theme::ICON),
                            "Retry",
                            Kind::Plain,
                        )
                        .clicked()
                        {
                            asks.push(SettingsAsk::Read);
                        }
                    } else {
                        Self::busy(ui, "Reading settings…");
                    }
                    return;
                }

                if let Some(why) = self.state.read_failed.as_ref().filter(|_| needs_accounts) {
                    ui.label(RichText::new(why.as_str()).color(t.red));
                    ui.add_space(theme::SECTION_GAP);
                }

                match self.state.section {
                    Section::Github => self.github(ui, asks),
                    Section::Jira => JiraSection {
                        settings: self.state,
                    }
                    .ui(ui, asks),
                    Section::Credentials => self.credentials(ui),
                    Section::Keys => KeysSection {
                        settings: self.state,
                    }
                    .ui(ui, asks),
                    Section::Appearance => AppearanceSection {
                        settings: self.state,
                    }
                    .ui(ui, asks),
                    table => {
                        FieldsSection {
                            settings: self.state,
                            folds: self.folds,
                            key: table.table_key().unwrap_or_default(),
                        }
                        .ui(ui, asks);
                        if table == Section::Updates {
                            ui.add_space(theme::SECTION_GAP);
                            if self.state.update_check.ui(ui) {
                                asks.push(SettingsAsk::CheckUpdates);
                            }
                        }
                    }
                }
                ui.add_space(theme::KIT_SECTION_GAP);
                if ui
                    .button("Undo last save")
                    .on_hover_text(
                        "Lists what the last save changed, then asks before putting it back",
                    )
                    .clicked()
                {
                    asks.push(SettingsAsk::Tool(ToolAsk::Undo));
                }
            });
    }

    /// Search settings: the settings of every section that have the words, in a field over the page. The index counts them.
    fn find_field(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let mut find = self.state.find.clone();
        let res = ui.add(
            TextEdit::singleline(&mut find)
                .hint_text("Search settings")
                .desired_width(theme::KIT_PREVIEW_MIN),
        );
        res.widget_info(|| {
            egui::WidgetInfo::labeled(egui::accesskit::Role::SearchInput, true, "Search settings")
        });
        if res.changed() {
            asks.push(SettingsAsk::Find(find));
        }
        ui.add_space(theme::SECTION_GAP);
    }

    fn github(&mut self, ui: &mut Ui, asks: &mut Vec<SettingsAsk>) {
        let t = theme::tokens(ui.ctx());
        let Some(gh) = self.state.accounts.as_ref().map(|a| a.github.clone()) else {
            return;
        };

        if !gh.answered {
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.muted, true);
                ui.label(RichText::new("Unknown: GitHub does not answer").color(t.muted));
            });
        } else if !gh.signed_in.is_empty() {
            let host = gh.effective_host();
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.green, true);
                ui.label(
                    RichText::new(format!("Signed in as {} on {host}", gh.signed_in)).color(t.text),
                );
            });
        } else {
            let signing_in = self.state.signing_in.is_some()
                || self.state.sign_in_after_save
                || gh.sign_in.as_ref().is_some_and(|s| !s.done);
            let why = if gh.why.is_empty() {
                "Not signed in"
            } else {
                gh.why.as_str()
            };
            ui.horizontal_wrapped(|ui| {
                controls::dot(ui, t.red, true);
                ui.label(RichText::new(why).color(t.text));
                let btn = ui.add_enabled(
                    !signing_in,
                    controls::button_face(
                        Icon::External.image(theme::ICON),
                        "Sign in",
                        Kind::Plain,
                        t,
                    ),
                );
                if btn.clicked() {
                    asks.push(SettingsAsk::SignIn);
                }
            });
        }

        if let Some(sign_in) = &gh.sign_in {
            if !sign_in.done {
                ui.add_space(theme::ROW_GAP);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Open").color(t.text));
                    controls::web_link(ui, &sign_in.link, &sign_in.link);
                    if !sign_in.code.is_empty() {
                        ui.label(RichText::new("and enter").color(t.text));
                        ui.add(
                            egui::Label::new(
                                RichText::new(sign_in.code.as_str())
                                    .font(theme::semibold(theme::BODY))
                                    .color(t.text),
                            )
                            .selectable(true),
                        );
                    }
                });
            } else if !sign_in.ok {
                for line in &sign_in.said {
                    ui.add_space(theme::ROW_GAP);
                    ui.label(RichText::new(line.as_str()).color(t.red));
                }
            }
        }
        if let Some(why) = &self.state.sign_in_failed {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(why.as_str()).color(t.red));
        }

        ui.add_space(theme::KIT_SECTION_GAP);
        if let Some(set) = Self::text_field(
            self.state,
            ui,
            "github_host",
            "Host",
            &gh.host,
            &gh.host_default,
            "github.com, or your Enterprise host.",
        ) {
            asks.push(set);
        }

        ui.add_space(theme::KIT_SECTION_GAP);
        if let Some(set) = Self::text_field(
            self.state,
            ui,
            "me",
            "Your login",
            &gh.me,
            "",
            "The account gh is logged in as. A wrong one would post reviews under another name.",
        ) {
            asks.push(set);
        }

        ui.add_space(theme::KIT_SECTION_GAP);
        let checking = self.state.checking_access.is_some() || self.state.check_after_save;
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
            RichText::new(
                "Asks GitHub who you are and whether each repo reads, with the values as typed. Saves nothing.",
            )
            .color(t.muted),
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
        let t = theme::tokens(ui.ctx());
        let label = ui.label(
            RichText::new(name)
                .font(theme::semibold(theme::BODY))
                .color(t.text),
        );
        ui.add_space(theme::ROW_GAP);
        let ask = state.edit(ui, key, saved, hint, label.id, theme::KIT_PREVIEW_MIN);
        state.status(ui, key);
        ui.add_space(theme::ROW_GAP);
        ui.label(RichText::new(help).color(t.muted));
        ask
    }

    fn credentials(&self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        let Some(accounts) = &self.state.accounts else {
            return;
        };
        let claude = &accounts.credentials.claude;
        ui.horizontal_wrapped(|ui| {
            let colour = if claude.signed_in { t.green } else { t.red };
            controls::dot(ui, colour, true);
            ui.label(
                RichText::new("Claude Code")
                    .font(theme::semibold(theme::BODY))
                    .color(t.text),
            );
            if claude.signed_in {
                ui.label(RichText::new("Signed in").color(t.text));
            } else {
                let why = if claude.why.is_empty() {
                    "claude is not logged in"
                } else {
                    claude.why.as_str()
                };
                ui.label(RichText::new(why).color(t.red));
            }
        });
        if !claude.signed_in {
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new("Run claude auth login in a terminal.").color(t.muted));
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
