use std::collections::BTreeSet;
use std::path::Path;

pub const KIND_SHEETS: [(&str, &str); 9] = [
    ("button", "plain-button"),
    ("header", "fold-header"),
    ("input", "text-field"),
    ("link", "link"),
    ("menu", "menu"),
    ("read", "facts"),
    ("select", "dropdown"),
    ("switch", "switch"),
    ("tick box", "checkbox"),
];

pub struct Listed;

impl Listed {
    fn read(name: &str) -> String {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../dev/specs")
            .join(name);
        std::fs::read_to_string(&file).unwrap_or_else(|err| panic!("{}: {err}", file.display()))
    }

    pub fn components() -> Vec<String> {
        let page = Self::read("design-system.md");
        let mut inside = false;
        let mut found = Vec::new();
        for line in page.lines() {
            if line.starts_with("## ") {
                inside = line == "## Components";
            } else if let Some(rest) = line.strip_prefix("- `").filter(|_| inside) {
                if let Some((id, _)) = rest.split_once('`') {
                    found.push(id.to_string());
                }
            }
        }
        found
    }

    pub fn control_kinds() -> BTreeSet<String> {
        let list = Self::read("controls-list.md");
        let mut inside = false;
        let mut kinds = BTreeSet::new();
        for line in list.lines() {
            if line.starts_with("## ") {
                inside = matches!(line, "## Cards" | "## Replaced");
                continue;
            }
            let Some(line) = line.strip_prefix("- ").filter(|_| inside) else {
                continue;
            };
            let first = line.split(" · ").next().unwrap_or_default();
            kinds.extend(Self::kinds_in(first));
        }
        kinds
    }

    fn kinds_in(words: &str) -> Vec<String> {
        words
            .split('(')
            .skip(1)
            .filter_map(|after| after.split_once(')'))
            .map(|(inside, _)| inside)
            .filter(|inside| {
                inside.split(' ').count() <= 2
                    && inside.chars().all(|c| c.is_ascii_lowercase() || c == ' ')
            })
            .map(str::to_string)
            .collect()
    }
}
