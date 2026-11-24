// The menu a right click on the menu-bar icon opens (the Swift app's plain menu): the state in a line, the update when one waits,
// Open PR Watch, Check Now, Power On, Settings…, Open at Login, Uninstall and Quit. A left click opens the panel instead. The
// entries are worked out here from what `prw` says; the Mac's menu (`macbar.rs`) draws them and sends back the choice.
use crate::panel::PanelAnswer;

/// What a row of the menu does when it is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    OpenWindow,
    CheckNow,
    PowerOn,
    Settings,
    Update,
    ToggleLogin,
    Uninstall,
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// The state, as words that cannot be chosen.
    Line(String),
    Item {
        choice: Choice,
        title: String,
        enabled: bool,
        /// A tick, for a switch; none for a plain row.
        checked: Option<bool>,
    },
    Separator,
}

/// What the menu is made from.
pub struct TrayMenu<'a> {
    /// What `prw` last said; none while it has said nothing.
    pub answer: Option<&'a PanelAnswer>,
    /// Why it said nothing, when that is known.
    pub lost: Option<&'a str>,
    /// A check runs.
    pub checking: bool,
    pub login_on: Option<bool>,
}

impl TrayMenu<'_> {
    pub fn entries(&self) -> Vec<Entry> {
        let configured = self.answer.is_some_and(|answer| answer.configured);
        let off = self.answer.is_some_and(|answer| answer.off);
        let item = |choice, title: &str, enabled: bool| Entry::Item {
            choice,
            title: title.into(),
            enabled,
            checked: None,
        };
        let line = match self.answer {
            Some(answer) if !answer.line.is_empty() => answer.line.clone(),
            Some(_) => "Nothing waits for you".into(),
            None => self.lost.unwrap_or("Starting…").into(),
        };
        let mut entries = vec![Entry::Line(line)];
        if let Some(update) = self.answer.and_then(|answer| answer.update.as_ref()) {
            entries.push(item(
                Choice::Update,
                &format!("Update to {}…", update.version),
                true,
            ));
        }
        entries.push(Entry::Separator);
        entries.push(item(Choice::OpenWindow, "Open PR Watch", true));
        let check = if self.checking {
            "Checking…"
        } else {
            "Check Now"
        };
        entries.push(item(Choice::CheckNow, check, configured && !off));
        if off {
            entries.push(item(Choice::PowerOn, "Power On", configured));
        }
        entries.push(item(Choice::Settings, "Settings…", true));
        entries.push(Entry::Separator);
        entries.push(Entry::Item {
            choice: Choice::ToggleLogin,
            title: "Open at Login".into(),
            enabled: self.login_on.is_some(),
            checked: self.login_on,
        });
        entries.push(item(Choice::Uninstall, "Uninstall PR Watch…", true));
        entries.push(Entry::Separator);
        entries.push(item(Choice::Quit, "Quit PR Watch (stops watching)", true));
        entries
    }
}

impl Choice {
    const ALL: [Choice; 8] = [
        Choice::OpenWindow,
        Choice::CheckNow,
        Choice::PowerOn,
        Choice::Settings,
        Choice::Update,
        Choice::ToggleLogin,
        Choice::Uninstall,
        Choice::Quit,
    ];

    /// The id a menu row carries, which the Mac's menu hands back when it is chosen.
    pub fn name(self) -> &'static str {
        match self {
            Choice::OpenWindow => "open-window",
            Choice::CheckNow => "check-now",
            Choice::PowerOn => "power-on",
            Choice::Settings => "settings",
            Choice::Update => "update",
            Choice::ToggleLogin => "toggle-login",
            Choice::Uninstall => "uninstall",
            Choice::Quit => "quit",
        }
    }

    /// The choice a row's id stands for.
    pub fn named(id: &str) -> Option<Choice> {
        Choice::ALL.into_iter().find(|choice| choice.name() == id)
    }
}
