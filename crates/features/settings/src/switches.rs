//! The switches the page, the panel and the words flip in config.json: each one's key and name once. A repo's switch
//! is on unless turned off there (the key is not written when on).

use prw_core::action::Hours;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

use crate::file::{hours_of, hours_on, read_raw};
use crate::save::save;
use crate::{pattern, set, Error};

pub struct Switch {
    /// What the page and the words call it (`auto-fix` of `auto-fix-on`).
    pub id: &'static str,
    pub path: &'static [&'static str],
    pub name: &'static str,
    /// What it gives when turned on, in one sentence.
    pub short: &'static str,
}

pub const SWITCHES: [Switch; 10] = [
    Switch {
        id: "auto-review",
        path: &["auto_review", "on"],
        name: "Automatic review",
        short: "A new PR or push of a teammate's gets a review by itself.",
    },
    Switch {
        id: "notify",
        path: &["notifications", "on"],
        name: "Notifications",
        short: "",
    },
    Switch {
        id: "auto-rebase",
        path: &["auto_rebase", "on"],
        name: "Auto-rebase",
        short: "A PR that falls behind main is rebased and pushed.",
    },
    Switch {
        id: "mine-review",
        path: &["auto_review", "mine", "on"],
        name: "Private review",
        short: "Each new PR and push of yours gets a private review.",
    },
    Switch {
        id: "auto-fix",
        path: &["auto_fix", "on"],
        name: "Auto-fix",
        short: "Findings, comments and failing checks go to the PR's session to fix.",
    },
    Switch {
        id: "auto-push",
        path: &["auto_push", "on"],
        name: "Auto-push",
        short: "The fixes go up once the review has read them.",
    },
    Switch {
        id: "auto-merge",
        path: &["auto_merge", "on"],
        name: "Auto-merge",
        short: "An approved PR with green checks and nothing open is merged.",
    },
    Switch {
        id: "ticket-plan",
        path: &["tickets", "auto_plan"],
        name: "Plan by itself",
        short: "Your To Do tickets get a session that writes a plan.",
    },
    Switch {
        id: "ticket-build",
        path: &["tickets", "auto_build"],
        name: "Build by itself",
        short: "A ready plan is built, with a test per criterion and a PR.",
    },
    Switch {
        id: "ticket-full",
        path: &["tickets", "auto_full"],
        name: "Fully automatic",
        short: "Started tickets' PRs get Auto-fix and Auto-push; their Jira moves ask nothing.",
    },
];

pub fn find(id: &str) -> Option<&'static Switch> {
    SWITCHES.iter().find(|switch| switch.id == id)
}

/// A word `<id>-on` or `<id>-off`: the switch and which way.
pub fn of_word(word: &str) -> Option<(&'static Switch, bool)> {
    let (id, way) = word.rsplit_once('-')?;
    Some((
        find(id)?,
        match way {
            "on" => true,
            "off" => false,
            _ => return None,
        },
    ))
}

/// Flip a switch everywhere, or (`repo`) a repo's own Automatic review switch. Answers the line to print.
pub fn flip(
    state_dir: &StateDir,
    switch: &Switch,
    on: bool,
    repo: Option<&str>,
    who: &str,
) -> Result<String, Error> {
    let Some(name) = repo else {
        set::key(state_dir, switch.path, json!(on), who)?;
        let said = if on && !switch.short.is_empty() {
            format!("{} on. {}", switch.name, switch.short)
        } else {
            format!("{} {}", switch.name, if on { "on" } else { "off" })
        };
        return Ok(said);
    };
    if switch.id != "auto-review" {
        return Err(Error::Refused(format!(
            "{} has no switch per repo",
            switch.name
        )));
    }
    let mut raw = set::open(state_dir)?;
    let hit = raw["repos"].as_array_mut().and_then(|repos| {
        repos
            .iter_mut()
            .find(|entry| entry["name"] == json!(name) || entry["repo"] == json!(name))
    });
    let Some(entry) = hit else {
        return Err(Error::UnknownRepo(name.to_string()));
    };
    match (entry.as_object_mut(), on) {
        (Some(map), true) => map.remove("auto_review"),
        (Some(map), false) => map.insert("auto_review".into(), json!(false)),
        (None, _) => None,
    };
    save(state_dir, &raw, false, who)?;
    Ok(format!(
        "{} {} for {name}",
        switch.name,
        if on { "on" } else { "off" }
    ))
}

/// `auto-review-hours <from> <to>` or `on` or `off`: the working hours, local time, 24 h.
pub fn hours(state_dir: &StateDir, said: Hours, who: &str) -> Result<String, Error> {
    match said {
        Hours::On => put_hours(state_dir, ("", ""), Some(true), who),
        Hours::Off => put_hours(state_dir, ("", ""), Some(false), who),
        Hours::Window { from, to } => put_hours(state_dir, (from, to), Some(true), who),
    }
}

/// The working hours as the page's picker says them (`from`, `to`, `on`): an empty time keeps the saved one, a switch
/// left out (`None`) keeps the switch. A wrong time saves nothing.
pub fn put_hours(
    state_dir: &StateDir,
    (from, to): (&str, &str),
    on: Option<bool>,
    who: &str,
) -> Result<String, Error> {
    let raw = read_raw(state_dir)?.unwrap_or_else(|| json!({}));
    let saved = hours_of(&raw);
    let time = |given: &str, end: &str, default: &str| {
        if given.trim().is_empty() {
            Ok(saved[end]
                .as_str()
                .and_then(pattern::hhmm)
                .unwrap_or_else(|| default.to_string()))
        } else {
            pattern::hhmm(given).ok_or(Error::Refused(
                "a time of day, 24 h (HH:MM, e.g. 08:00)".into(),
            ))
        }
    };
    let (from, to) = (time(from, "from", "08:00")?, time(to, "to", "19:00")?);
    let on = on.unwrap_or_else(|| hours_on(&raw));
    set::key(
        state_dir,
        &["working_hours"],
        json!({"on": on, "from": from, "to": to}),
        who,
    )?;
    Ok(if on {
        format!("Working hours: {}", window(&from, &to))
    } else {
        "Working hours off: it works at any hour".into()
    })
}

fn window(from: &str, to: &str) -> String {
    if from == to {
        "all day".into()
    } else {
        format!("{from}–{to}")
    }
}

/// Whether now is inside the working hours, and how they read.
pub fn hours_words(raw: &Value, minutes: u32) -> (String, bool) {
    let saved = hours_of(raw);
    let end = |key: &str, default: &str| {
        saved[key]
            .as_str()
            .and_then(pattern::hhmm)
            .unwrap_or_else(|| default.into())
    };
    let (from, to) = (end("from", "08:00"), end("to", "19:00"));
    if !hours_on(raw) {
        return ("always".into(), true);
    }
    let at = |text: &str| {
        text.split_once(':').map_or(0, |(h, m)| {
            h.parse::<u32>().unwrap_or(0) * 60 + m.parse::<u32>().unwrap_or(0)
        })
    };
    (
        window(&from, &to),
        prw_core::settings::within(Some((at(&from), at(&to))), minutes),
    )
}
