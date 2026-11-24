// The controls list as a test reads it: the control lines of `dev/specs/controls-list.md`, each with the window's segment(s).
// A control line is a `- ` line under a card or under Replaced; a `page only:` line is no control. Its first part is the
// control's words and its kind, then come ` · ` parts: backticked requests, and the window's segments, each of them
//   `window: <pane> › <label>`          the control by its pane (as the View menu names it) and its accessible label,
//   `asks first`                        after a window segment: its press shows a question first,
//   `sends <request>`                   anywhere in the line, no backticks: a request the window sends that is not the page's,
//   `window: dropped`, then `DECISIONS "<title>"`   the window drops it on purpose,
//   `window: missing <pane> › <label>`  the window has not got it yet (reported in `no_listed_control_is_missing_from_the_window`).
use std::path::{Path, PathBuf};

/// One control line of the list.
pub struct Listed {
    pub text: String,
    parts: Vec<Part>,
}

enum Part {
    Window(Control),
    Dropped,
    Decision(String),
    Missing(String),
}

/// One control of the window a line names.
#[derive(Clone)]
pub struct Control {
    pub pane: String,
    pub label: String,
    pub asks: bool,
    pub locked: bool,
}

impl Control {
    /// The name a scene is found by: `<pane> › <label>`.
    pub fn key(&self) -> String {
        format!("{} › {}", self.pane, self.label)
    }
}

impl Listed {
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// Every control line of the list, in order.
    pub fn read() -> Vec<Listed> {
        let file = Self::root().join("dev/specs/controls-list.md");
        let list = std::fs::read_to_string(&file).unwrap_or_else(|err| panic!("{file:?}: {err}"));
        let mut inside = false;
        let mut lines = Vec::new();
        for line in list.lines() {
            if line.starts_with("## ") {
                inside = matches!(line, "## Cards" | "## Replaced");
            } else if inside && line.starts_with("- ") && !line.starts_with("- page only:") {
                lines.push(Self::of(line));
            }
        }
        lines
    }

    /// One control line as the list writes it, with or without its leading `- `.
    pub fn of(line: &str) -> Listed {
        let mut parts = Vec::new();
        // a label with ` · ` in it (a tab's "Errors · 2 open") comes in pieces: the pieces that follow a window segment and
        // are no segment of their own belong to its label
        let mut in_label = false;
        for part in line.trim_start_matches("- ").split(" · ").skip(1) {
            let segment = part.starts_with("window: ")
                || part == "asks first"
                || part.starts_with("locked: ")
                || part.starts_with("sends ")
                || part.starts_with("DECISIONS \"");
            if in_label && !segment {
                if let Some(Part::Window(control)) = parts.last_mut() {
                    control.label.push_str(" · ");
                    control.label.push_str(part);
                }
                continue;
            }
            in_label = part.starts_with("window: ")
                && !part.starts_with("window: dropped")
                && !part.starts_with("window: missing");
            if let Some(window) = part.strip_prefix("window: ") {
                if window == "dropped" {
                    parts.push(Part::Dropped);
                } else if let Some(key) = window.strip_prefix("missing") {
                    parts.push(Part::Missing(key.trim().to_string()));
                } else if let Some((pane, label)) = window.split_once(" › ") {
                    parts.push(Part::Window(Control {
                        pane: pane.into(),
                        label: label.into(),
                        asks: false,
                        locked: false,
                    }));
                }
            } else if part == "asks first" {
                if let Some(Part::Window(control)) = parts.last_mut() {
                    control.asks = true;
                }
            } else if let Some(why) = part.strip_prefix("locked: ") {
                if let Some(Part::Window(control)) = parts.last_mut() {
                    control.locked = !why.trim().is_empty();
                }
            } else if let Some(title) = part
                .strip_prefix("DECISIONS \"")
                .and_then(|rest| rest.strip_suffix('"'))
            {
                parts.push(Part::Decision(title.into()));
            }
        }
        Listed {
            text: line.trim_start_matches("- ").to_string(),
            parts,
        }
    }

    /// The controls of the window this line names.
    pub fn controls(&self) -> Vec<Control> {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Window(control) => Some(control.clone()),
                _ => None,
            })
            .collect()
    }

    /// The line's text when it says nothing of the window.
    pub fn unsaid(&self) -> Option<String> {
        let said = self
            .parts
            .iter()
            .any(|part| matches!(part, Part::Window(_) | Part::Dropped | Part::Missing(_)));
        (!said).then(|| self.text.clone())
    }

    /// The decision this line names when it drops its control: the line and the title.
    pub fn dropped(&self) -> Vec<(String, String)> {
        let dropped = self.parts.iter().any(|part| matches!(part, Part::Dropped));
        let titles = self.parts.iter().filter_map(|part| match part {
            Part::Decision(title) => Some(title.clone()),
            _ => None,
        });
        if !dropped {
            return Vec::new();
        }
        let titles: Vec<String> = titles.collect();
        if titles.is_empty() {
            return vec![(self.text.clone(), String::new())];
        }
        titles
            .into_iter()
            .map(|title| (self.text.clone(), title))
            .collect()
    }

    /// The controls this line says the window lacks, as `<pane> › <label>` (empty when it names none).
    pub fn missing(&self) -> Vec<(String, String)> {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Missing(key) if !key.is_empty() => Some((self.text.clone(), key.clone())),
                _ => None,
            })
            .collect()
    }

    pub fn is_missing(&self) -> bool {
        self.parts
            .iter()
            .any(|part| matches!(part, Part::Missing(_)))
    }

    /// Whether the line names `request`: in backticks, as the page sends it, or after `sends`, as the window does when it
    /// asks `prw` another way. The request ends there: `GET /api/health` is not `GET /api/health_old`.
    pub fn names(&self, request: &str) -> bool {
        self.text.match_indices(request).any(|(at, _)| {
            let after = self.text[at + request.len()..].chars().next();
            !after.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '/')
        })
    }

    /// The titles of DECISIONS.md.
    pub fn decision_titles() -> Vec<String> {
        let file = Self::root().join("DECISIONS.md");
        let text = std::fs::read_to_string(&file).unwrap_or_else(|err| panic!("{file:?}: {err}"));
        text.lines()
            .filter_map(|line| line.strip_prefix("- **["))
            .filter_map(|rest| rest.split("](").next())
            .map(str::to_string)
            .collect()
    }
}
