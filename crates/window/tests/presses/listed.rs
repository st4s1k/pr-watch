use super::row::TargetPane;
use crate::controls::list::Listed;
use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Bar,
    Pane(TargetPane),
}

pub struct ListedIndex {
    labels: HashSet<(String, String)>,
    dialogs: HashSet<(String, String)>,
    chrome: HashSet<String>,
}

impl ListedIndex {
    pub fn global() -> &'static ListedIndex {
        static INDEX: OnceLock<ListedIndex> = OnceLock::new();
        INDEX.get_or_init(Self::read)
    }

    fn read() -> ListedIndex {
        let mut index = ListedIndex {
            labels: HashSet::new(),
            dialogs: HashSet::new(),
            chrome: prw_window::pane::Pane::ALL
                .iter()
                .map(|pane| pane.title().to_string())
                .collect(),
        };
        for listed in Listed::read() {
            let external =
                listed.text.contains("opens GitHub") || listed.text.contains("opens Jira");
            let opens_settings = listed.text.contains("opens /settings");
            for control in listed.controls() {
                if control.locked || external || (control.pane == "Top bar" && opens_settings) {
                    continue;
                }
                if matches!(control.pane.as_str(), "Top bar" | "Icon bar") {
                    index.chrome.insert(control.label.clone());
                }
                let place = (control.pane.clone(), Self::without_ids(&control.label));
                if control.asks {
                    index.dialogs.insert(place.clone());
                }
                index.labels.insert(place);
            }
        }
        index
    }

    pub fn has(&self, pane: TargetPane, label: &str) -> bool {
        let recent = (pane == TargetPane::Recent).then_some("Activity");
        [pane.name(), "Top bar", "Detail"]
            .into_iter()
            .chain(recent)
            .any(|place| {
                self.labels
                    .contains(&(place.into(), Self::without_ids(label)))
            })
    }

    pub fn is_chrome(&self, label: &str) -> bool {
        let title = label.split_once(": ").map_or(label, |(title, _)| title);
        self.chrome.contains(label) || self.chrome.contains(title)
    }

    pub fn is_dialog(&self, pane: TargetPane, label: &str) -> bool {
        [pane.name(), "Top bar", "Detail"].into_iter().any(|place| {
            self.dialogs
                .contains(&(place.into(), Self::without_ids(label)))
        })
    }

    pub fn place(&self, pane: TargetPane, label: &str) -> Place {
        if self.is_chrome(label) {
            Place::Bar
        } else {
            Place::Pane(pane)
        }
    }

    pub fn without_ids(label: &str) -> String {
        let mut plain = String::with_capacity(label.len());
        for c in label.chars() {
            let c = if c.is_ascii_digit() { '0' } else { c };
            if c != '0' || !plain.ends_with('0') {
                plain.push(c);
            }
        }
        plain
    }
}
