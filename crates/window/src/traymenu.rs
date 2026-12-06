use crate::panel::PanelAnswer;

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
    #[cfg(feature = "dev")]
    DevPauseAll,
    #[cfg(feature = "dev")]
    DevResumeAll,
    #[cfg(feature = "dev")]
    DevStopNow,
    #[cfg(feature = "dev")]
    DevStopAfter,
    #[cfg(feature = "dev")]
    DevStartAll,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Line(String),
    Item {
        choice: Choice,
        title: String,
        enabled: bool,
        checked: Option<bool>,
    },
    Separator,
}

pub struct TrayMenu<'a> {
    pub answer: Option<&'a PanelAnswer>,
    pub lost: Option<&'a str>,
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

    #[cfg(feature = "dev")]
    pub fn entries_with_dev(&self, dev: Option<&prw_dev::tray::menu::Shown>) -> Vec<Entry> {
        let mut entries = self.entries();
        let Some(shown) = dev else {
            return entries;
        };
        let item = |choice, title: &str, enabled: bool| Entry::Item {
            choice,
            title: title.into(),
            enabled,
            checked: None,
        };
        let insert_at = entries.len().saturating_sub(2);
        let mut dev_entries = vec![Entry::Separator];
        for row in &shown.rows {
            dev_entries.push(Entry::Line(row.clone()));
        }
        dev_entries.push(Entry::Separator);
        dev_entries.push(if shown.all_paused {
            item(Choice::DevResumeAll, "Resume all runners", shown.runs)
        } else {
            item(Choice::DevPauseAll, "Pause all runners", shown.runs)
        });
        if shown.runs {
            dev_entries.push(item(Choice::DevStopNow, "Stop all runners now", true));
            dev_entries.push(item(
                Choice::DevStopAfter,
                "Stop all runners after current items",
                true,
            ));
        } else {
            dev_entries.push(item(Choice::DevStartAll, "Start all runners", true));
        }
        entries.splice(insert_at..insert_at, dev_entries);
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

    #[cfg(feature = "dev")]
    const DEV_ALL: [Choice; 5] = [
        Choice::DevPauseAll,
        Choice::DevResumeAll,
        Choice::DevStopNow,
        Choice::DevStopAfter,
        Choice::DevStartAll,
    ];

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
            #[cfg(feature = "dev")]
            Choice::DevPauseAll => "dev-pause-all",
            #[cfg(feature = "dev")]
            Choice::DevResumeAll => "dev-resume-all",
            #[cfg(feature = "dev")]
            Choice::DevStopNow => "dev-stop-now",
            #[cfg(feature = "dev")]
            Choice::DevStopAfter => "dev-stop-after",
            #[cfg(feature = "dev")]
            Choice::DevStartAll => "dev-start-all",
        }
    }

    pub fn named(id: &str) -> Option<Choice> {
        let base = Choice::ALL.into_iter().find(|choice| choice.name() == id);
        #[cfg(feature = "dev")]
        {
            base.or_else(|| {
                Choice::DEV_ALL
                    .into_iter()
                    .find(|choice| choice.name() == id)
            })
        }
        #[cfg(not(feature = "dev"))]
        base
    }
}
