mod section;
mod state;

pub use section::{NarrowView, ReposTab, Section, SettingsAsk};
pub use state::{SettingsState, SIGN_IN_EVERY};

use crate::accounts::HostLogin;
use crate::appearance::{AppearanceSection, LookRow};
use crate::ask::Ask;
use crate::fieldssection::FieldsSection;
use crate::folds::Folds;
use crate::framelayout::ChatTabSide;
use crate::jirasettings::JiraSection;
use crate::keysettings::KeysSection;
use crate::longlist::LongList;
use crate::settingrow::SettingRow;
use crate::slacksettings::SlackSection;
use crate::tokenrow::TokenRow;
use crate::tools::ToolAsk;
use crate::undodialog::UndoDialog;
use crate::uninstalldialog::UninstallDialog;
use eframe::egui::{self, CentralPanel, Frame, Panel, RichText, ScrollArea, Ui};
use prw_ui::controls::{self, Kind};
use prw_ui::icons::Icon;
use prw_ui::spin::Spin;
use prw_ui::theme;
use prw_ui::widgets;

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
                if widgets::tooltip(
                    widgets::link(ui, "Undo last save", false),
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
        ui.add_space(theme::SECTION_BREAK);
        ui.separator();
        ui.add_space(theme::ROW_GAP);
        Self::account_head(ui, "Slack");
        SlackSection {
            settings: self.state,
        }
        .ui(ui, asks);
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
