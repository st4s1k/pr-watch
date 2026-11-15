//! One line of the actions or settings log, worded for the Activity sheet.

/// Lines of the settings log that are Settings changes as they stand.
const SETTINGS_LINES: [&str; 3] = [
    "team preset",
    "settings imported from ",
    "watcher moved here from ",
];

/// One line of the actions or settings log, worded for the sheet.
pub struct Said {
    pub kind: &'static str,
    pub repo: Option<String>,
    pub number: Option<u64>,
    pub short: String,
    /// The review or comment the line names, when GitHub gave one.
    pub link: Option<String>,
}

impl Said {
    fn config(short: String) -> Self {
        Self {
            kind: "config",
            repo: None,
            number: None,
            short,
            link: None,
        }
    }

    fn capitalised(text: &str) -> String {
        let mut chars = text.chars();
        chars.next().map_or(String::new(), |first| {
            first.to_uppercase().chain(chars).collect()
        })
    }

    /// `pr-watch [auto-]updated <from> -> <to>[ (app)]`.
    fn update(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("pr-watch ")?;
        let (how, rest) = match rest.strip_prefix("auto-updated ") {
            Some(rest) => ("Updated by itself", rest),
            None => ("Updated", rest.strip_prefix("updated ")?),
        };
        let mut words = rest.split(' ');
        let (from, arrow, to) = (words.next()?, words.next()?, words.next()?);
        let app = if words.next() == Some("(app)") {
            " (the app)"
        } else {
            ""
        };
        (arrow == "->").then(|| Self {
            kind: "update",
            repo: None,
            number: None,
            short: format!("{how} {from} → {to}{app}"),
            link: None,
        })
    }

    /// What the body of a `<name> PR <n>: <body>` line did: a background review, or a hold of the old Stale-main guard.
    fn pr_action(body: &str) -> Option<(&'static str, String)> {
        let why = if body.contains("conflicts with") {
            "conflicts with main"
        } else {
            "checks ran on old main"
        };
        if let Some(review) = body.strip_prefix("background review ") {
            let what = review.split(" (tmux ").next()?.split("; ").next()?;
            if ["not started", "may be waiting", "dropped from"]
                .iter()
                .any(|start| what.starts_with(start))
            {
                return None;
            }
            let tail = if what == "started" {
                " in the background"
            } else {
                ""
            };
            return Some(("review", format!("review {what}{tail}")));
        }
        let released = body.find("released from ").and_then(|at| {
            let rest = &body[at + "released from ".len()..];
            let (from, reason) = rest.split_once(" (")?;
            let reason = reason.split_once(')')?.0;
            Some(format!("released: {reason} (from {from})"))
        });
        let short = if body.starts_with("request changes") {
            format!("held: {why}")
        } else if body.starts_with("comment: ") {
            format!("noted in a comment: {why}")
        } else if body.contains("unblocked from the dashboard") {
            "unblocked by you".to_string()
        } else if let Some(released) = released {
            released
        } else if body.starts_with("dismiss") && body.contains("cancelled its block") {
            "old hold dismissed: a new one replaces it".to_string()
        } else if body.starts_with("dismiss") {
            "released: checks now on latest main".to_string()
        } else {
            return None;
        };
        Some(("guard", short))
    }

    /// A line of the log (without its time) as the sheet words it; None for a line that is not such an action.
    pub fn of(text: &str) -> Option<Self> {
        let (text, link) = match text.rsplit_once(" · ") {
            Some((front, url)) if url.starts_with("http") && !url.contains(' ') => {
                (front, Some(url.to_string()))
            }
            _ => (text, None),
        };
        if let Some(changed) = text.strip_prefix("config changed: ") {
            return Some(Self::config(format!("Settings changed: {changed}")));
        }
        if SETTINGS_LINES.iter().any(|start| text.starts_with(start)) {
            return Some(Self::config(Self::capitalised(text)));
        }
        if let Some(done) = Self::update(text) {
            return Some(done);
        }
        let (name, rest) = text.split_once(" PR ")?;
        let (number, body) = rest.split_once(": ")?;
        let number: u64 = number.parse().ok()?;
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return None;
        }
        let (kind, short) = Self::pr_action(body)?;
        Some(Self {
            kind,
            repo: Some(name.to_string()),
            number: Some(number),
            short: format!("{name} #{number} {short}"),
            link,
        })
    }
}
