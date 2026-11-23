// The tools of Settings that read and press through `prw`: Repos & rules, Claude Code, the Jira statuses, the phone and Undo last
// save. `ToolAsk` is what a tool's drawing asks; `Tools` holds each tool's state, reads what the section on screen shows, sends
// each ask and takes each answer. The window keeps what `prw` last said and what is open or typed; it works out nothing.
use crate::claudetool::{ClaudeState, Editor};
use crate::phone::PhoneState;
use crate::prw::Prw;
use crate::repostool::ReposState;
use crate::settings::Section;
use crate::statuses::StatusesState;
use crate::undo::UndoState;
use crate::uninstall::UninstallState;
use serde_json::Value;
use std::sync::mpsc::{Receiver, TryRecvError};

/// What a tool's drawing asks of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum ToolAsk {
    /// The phone switched on or off.
    Phone(bool),
    ClaudeSwitch {
        which: String,
        on: bool,
    },
    /// "How it works" of this skill.
    ClaudeHow(String),
    /// Open SKILL.md of this skill.
    ClaudeReveal(String),
    /// Add them for me.
    ClaudeRules,
    ClaudeSave(Editor),
    ClaudeRemove(i64),
    /// The skill of Start in my session ("" for none).
    MinePick(String),
    /// Read again from Jira.
    StatusesAgain,
    /// A press of Repos & rules, under the key of the control it came from.
    Repos {
        key: String,
        body: Value,
    },
    /// Watch the typed owner/name.
    AddRepo(String),
    /// Open the Add repo dialog.
    OpenAddRepo,
    /// Undo last save pressed: opens its list.
    Undo,
    /// Undo these changes, of the list with this mark.
    UndoNow(String),
    /// Uninstall PR Watch pressed: its question opens.
    UninstallAsk,
    /// The yes of the Uninstall question: keep the settings or not.
    Uninstall {
        keep: bool,
    },
}

/// What a poll found that Settings must read again.
#[derive(Default, Clone, Copy)]
pub struct Polled {
    /// Jira was read now, or an undo was done: the plain fields are read again.
    pub fields: bool,
    /// The undo was done: everything on screen is read again.
    pub undone: bool,
}

/// Every tool's state.
#[derive(Default)]
pub struct Tools {
    pub phone: PhoneState,
    pub claude: ClaudeState,
    pub statuses: StatusesState,
    pub repos: ReposState,
    pub undo: UndoState,
    pub uninstall: UninstallState,
    /// A typed repo being added, and why the last add was refused.
    adding: Option<Receiver<Result<String, String>>>,
    pub add_failed: String,
}

impl Tools {
    /// Reads what `section` shows, once, the first time it is on screen.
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
            | Section::Credentials
            | Section::Keys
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

    /// Sends what a tool asked.
    pub fn send(&mut self, ask: ToolAsk, prw: &dyn Prw) {
        match ask {
            ToolAsk::Phone(on) => self.phone.switch(on, prw),
            ToolAsk::ClaudeSwitch { which, on } => self.claude.switch(&which, on, prw),
            ToolAsk::ClaudeHow(name) => self.claude.show_how(&name, prw),
            ToolAsk::ClaudeReveal(name) => self.claude.reveal(&name, prw),
            ToolAsk::ClaudeRules => self.claude.add_rules(prw),
            ToolAsk::ClaudeSave(editor) => self.claude.save_instruction(editor, prw),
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
            ToolAsk::OpenAddRepo => {}
            ToolAsk::Undo => self.undo.open(prw),
            ToolAsk::UndoNow(mark) => self.undo.undo(&mark, prw),
            ToolAsk::UninstallAsk => self.uninstall.ask(),
            ToolAsk::Uninstall { keep } => self.uninstall.uninstall(keep, prw),
        }
    }

    /// Takes the answers that came.
    pub fn poll(&mut self, prw: &dyn Prw, now: f64, section: Section) -> Polled {
        let mut polled = Polled::default();
        self.phone.poll(prw, now, section == Section::Phone);
        self.claude.poll(prw);
        polled.fields |= self.statuses.poll(prw);
        self.repos.poll(prw);
        polled.fields |= std::mem::take(&mut self.repos.changed);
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
                        self.repos.reread(prw);
                    }
                    Err(why) => self.add_failed = why,
                }
            }
        }
        polled
    }

    /// Reads what is on screen again, as after an undo or an added repo.
    pub fn reread(&mut self, prw: &dyn Prw) {
        self.repos.reread(prw);
        self.claude
            .feed
            .reread(|| prw.tool_read("/api/settings/claude".into()));
        self.phone
            .feed
            .reread(|| prw.tool_read("/api/phone".into()));
    }

    pub fn has_pending(&self) -> bool {
        self.phone.is_busy()
            || self.claude.is_busy()
            || self.statuses.is_busy()
            || self.repos.is_busy()
            || self.undo.is_busy()
            || self.uninstall.is_busy()
            || self.adding.is_some()
    }
}

/// The tools of the sections, by the key of the part that holds each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKey {
    Phone,
    /// One of the three Claude Code switches, by the word `prw install` knows it by.
    Claude(&'static str),
    Instructions,
    PermissionRules,
    /// The skill pick of Start in my session.
    Mine,
    Statuses,
    Repos,
    Groups,
    Rules,
    Effective,
    Presets,
    /// The reference repos' folders, one a line.
    Folders,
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
            "reference_repos" => ToolKey::Folders,
            "tools.refs" => ToolKey::Refs,
            _ => return None,
        })
    }
}
