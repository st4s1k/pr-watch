use crate::appearance::Appearance;
use crate::framelayout::ChatTabSide;
use crate::selfacting::SelfActing;
use crate::tools::ToolAsk;
use prw_answers::settings::ModelsSnapshot;
use std::collections::BTreeMap;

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

    pub(super) fn needs_accounts(self) -> bool {
        matches!(self, Section::Accounts | Section::Claude)
    }

    pub fn search_words(self) -> &'static str {
        match self {
            Section::General => {
                "appearance theme dark light chat tabs vertical left right top checking interval notifications updates logs branch"
            }
            Section::Accounts => {
                if cfg!(feature = "plus") {
                    "github jira slack token sign in"
                } else {
                    "github slack token sign in"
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
    TestSlack {
        token: String,
    },
    SaveSlackToken {
        token: String,
    },
    StartSlackPkce {
        client_id: String,
    },
    CancelSlackPkce,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NarrowView {
    #[default]
    List,
    Section,
}
