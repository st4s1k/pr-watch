use crate::claudetool::{ClaudeState, Editor};
use crate::phone::PhoneState;
use crate::prw::Prw;
use crate::repostool::ReposState;
use crate::settings::Section;
use crate::statuses::StatusesState;
use crate::undo::UndoState;
use crate::uninstall::UninstallState;
use serde_json::{json, Value};
use std::sync::mpsc::{Receiver, TryRecvError};

#[derive(Clone, Debug, PartialEq)]
pub enum ToolAsk {
    Phone(bool),
    ClaudeSwitch { which: String, on: bool },
    ClaudeHow(String),
    ClaudeReveal(String),
    ClaudeRules,
    ClaudeSave(Editor),
    ClaudeRemove(i64),
    MinePick(String),
    StatusesAgain,
    Repos { key: String, body: Value },
    AddRepo(String),
    OpenAddRepo,
    OpenAddReference,
    Undo,
    UndoNow(String),
    UninstallAsk,
    Uninstall { keep: bool },
}

impl ToolAsk {
    pub fn reference(what: &str, folder: &str) -> ToolAsk {
        ToolAsk::Repos {
            key: "refs".into(),
            body: json!({"do": what, "folder": folder}),
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Polled {
    pub fields: bool,
    pub undone: bool,
    pub repos: bool,
}

#[derive(Default)]
pub struct Tools {
    pub phone: PhoneState,
    pub claude: ClaudeState,
    pub statuses: StatusesState,
    pub repos: ReposState,
    pub undo: UndoState,
    pub uninstall: UninstallState,
    adding: Option<Receiver<Result<String, String>>>,
    pub add_failed: String,
}

impl Tools {
    pub fn ensure(&mut self, section: Section, prw: &dyn Prw) {
        match section {
            Section::Phone => self.phone.ensure(prw),
            Section::Claude => self.claude.ensure(prw),
            Section::Tickets => {
                self.claude.ensure(prw);
                self.statuses.ensure(prw);
            }
            Section::ReposRules => self.repos.ensure(prw),
            Section::Github
            | Section::Jira
            | Section::Shortcuts
            | Section::General
            | Section::Checking
            | Section::Automation
            | Section::Reviews
            | Section::MyPrs
            | Section::Updates
            | Section::Advanced
            | Section::Appearance => {}
        }
    }

    pub fn send(&mut self, ask: ToolAsk, prw: &dyn Prw) {
        match ask {
            ToolAsk::Phone(on) => self.phone.switch(on, prw),
            ToolAsk::ClaudeSwitch { which, on } => self.claude.switch(&which, on, prw),
            ToolAsk::ClaudeHow(name) => self.claude.show_how(&name, prw),
            ToolAsk::ClaudeReveal(name) => self.claude.reveal(&name, prw),
            ToolAsk::ClaudeRules => self.claude.add_rules(prw),
            ToolAsk::ClaudeSave(editor) => self.claude.save_instruction(&editor, prw),
            ToolAsk::ClaudeRemove(id) => self.claude.remove_instruction(id, prw),
            ToolAsk::MinePick(skill) => self.claude.pick_mine(&skill, prw),
            ToolAsk::StatusesAgain => self.statuses.again(prw),
            ToolAsk::Repos { key, body } => self.repos.send(&key, body, prw),
            ToolAsk::AddRepo(repo) => {
                if self.adding.is_none() {
                    self.add_failed.clear();
                    self.adding = Some(prw.add_repo(repo));
                }
            }
            ToolAsk::OpenAddRepo | ToolAsk::OpenAddReference => {}
            ToolAsk::Undo => self.undo.open(prw),
            ToolAsk::UndoNow(mark) => self.undo.undo(&mark, prw),
            ToolAsk::UninstallAsk => self.uninstall.ask(),
            ToolAsk::Uninstall { keep } => self.uninstall.uninstall(keep, prw),
        }
    }

    pub fn next_wait(&self, now: f64, section: Section) -> Option<f64> {
        self.phone.next_read(now, section == Section::Phone)
    }

    pub fn poll(&mut self, prw: &dyn Prw, now: f64, section: Section) -> Polled {
        let mut polled = Polled::default();
        self.phone.poll(prw, now, section == Section::Phone);
        self.claude.poll(prw);
        polled.fields |= self.statuses.poll(prw);
        self.repos.poll(prw);
        polled.repos = std::mem::take(&mut self.repos.changed);
        polled.fields |= polled.repos;
        self.undo.poll(prw);
        self.uninstall.poll();
        if std::mem::take(&mut self.undo.undone) {
            polled.undone = true;
            polled.fields = true;
            self.reread(prw);
        }
        if let Some(receiver) = &self.adding {
            let result = match receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("Add ended without an answer".into())),
            };
            if let Some(result) = result {
                self.adding = None;
                match result {
                    Ok(_) => {
                        self.repos.drafts.remove("add repo");
                        self.repos.refresh(prw);
                    }
                    Err(why) => self.add_failed = why,
                }
            }
        }
        polled
    }

    pub fn reread(&mut self, prw: &dyn Prw) {
        self.repos.reread(prw);
        self.claude
            .feed
            .reread(|| prw.tool_read("/api/settings/ai-provider".into()));
        self.phone
            .feed
            .reread(|| prw.tool_read("/api/phone".into()));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKey {
    Phone,
    Claude(&'static str),
    Instructions,
    PermissionRules,
    Mine,
    Statuses,
    Repos,
    Groups,
    Rules,
    Effective,
    Presets,
    Refs,
}

impl ToolKey {
    pub fn of(key: &str) -> Option<ToolKey> {
        Some(match key {
            "tools.phone" => ToolKey::Phone,
            "tools.review_skills" => ToolKey::Claude("review_skills"),
            "tools.waiting_prs" => ToolKey::Claude("waiting_prs"),
            "tools.ticket_workflow" => ToolKey::Claude("ticket_workflow"),
            "tools.instructions" => ToolKey::Instructions,
            "tools.permission_rules" => ToolKey::PermissionRules,
            "tools.mine" => ToolKey::Mine,
            "tools.statuses" => ToolKey::Statuses,
            "repos" => ToolKey::Repos,
            "groups" => ToolKey::Groups,
            "rules" => ToolKey::Rules,
            "tools.effective" => ToolKey::Effective,
            "tools.presets" => ToolKey::Presets,
            "tools.refs" => ToolKey::Refs,
            _ => return None,
        })
    }
}
