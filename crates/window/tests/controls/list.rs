use std::path::{Path, PathBuf};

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

#[derive(Clone)]
pub struct Control {
    pub pane: String,
    pub label: String,
    pub asks: bool,
    pub locked: bool,
    pub at_once: Option<String>,
}

impl Control {
    pub fn key(&self) -> String {
        format!("{} › {}", self.pane, self.label)
    }
}

impl Listed {
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    pub fn read() -> Vec<Listed> {
        let file = Self::root().join("dev/specs/controls-list.md");
        let list = std::fs::read_to_string(&file)
            .unwrap_or_else(|err| panic!("{}: {err}", file.display()));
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

    pub fn of(line: &str) -> Listed {
        let mut parts = Vec::new();
        let mut in_label = false;
        for part in line.trim_start_matches("- ").split(" · ").skip(1) {
            let segment = part.starts_with("window: ")
                || part == "asks first"
                || part.starts_with("locked: ")
                || part.starts_with("at once: ")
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
                        at_once: None,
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
            } else if let Some(what) = part.strip_prefix("at once: ") {
                if let Some(Part::Window(control)) = parts.last_mut() {
                    let what = what.trim();
                    if !what.is_empty() {
                        control.at_once = Some(what.to_string());
                    }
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

    pub fn controls(&self) -> Vec<Control> {
        self.parts
            .iter()
            .filter_map(|part| match part {
                Part::Window(control) => Some(control.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn unsaid(&self) -> Option<String> {
        let said = self
            .parts
            .iter()
            .any(|part| matches!(part, Part::Window(_) | Part::Dropped | Part::Missing(_)));
        (!said).then(|| self.text.clone())
    }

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

    pub fn names(&self, request: &str) -> bool {
        self.text.match_indices(request).any(|(at, _)| {
            let after = self.text[at + request.len()..].chars().next();
            !after.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '/')
        })
    }

    pub fn decision_titles() -> Vec<String> {
        let file = Self::root().join("DECISIONS.md");
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|err| panic!("{}: {err}", file.display()));
        text.lines()
            .filter_map(|line| line.strip_prefix("- **["))
            .filter_map(|rest| rest.split("](").next())
            .map(str::to_string)
            .collect()
    }
}
