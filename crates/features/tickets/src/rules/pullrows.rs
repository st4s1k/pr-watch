use prw_core::jira::adf;
use prw_jira::{PullTable, Section};
use serde_json::{json, Value};

use super::line::Line;
use super::markdown::Markdown;
use super::pull::Pull;
use super::pullref::PullRef;
use super::pullstate::PullState;
use super::statecell::StateCell;
use super::storyfacts::StoryFacts;

const HEADING: &str = "Pull requests";
const HEADER: &str = "| Subtask | What | Pull request | State |\n|---|---|---|---|";

struct Columns {
    subtask: Option<usize>,
    what: Option<usize>,
    pull: usize,
    state: Option<usize>,
    width: usize,
}

impl Columns {
    fn of(header: &Value) -> Option<Columns> {
        let cells = header["content"].as_array()?;
        let at = |name: &str| {
            cells
                .iter()
                .position(|cell| adf::plain(cell).to_lowercase().contains(name))
        };
        Some(Columns {
            subtask: at("subtask"),
            what: at("what"),
            pull: at("pull request")?,
            state: at("state"),
            width: cells.len(),
        })
    }
}

pub struct PullRows<'a> {
    pub facts: &'a StoryFacts,
    pub make: bool,
}

impl PullRows<'_> {
    fn make(nodes: &mut Vec<Value>) {
        let at = Section { name: HEADING }.open(nodes).end;
        nodes.insert(at, adf::to_adf(HEADER)["content"][0].clone());
    }

    pub fn draw(&self, nodes: &mut Vec<Value>) {
        if self.make && PullTable::find(nodes).is_none() {
            Self::make(nodes);
        }
        let Some(table) = PullTable::find(nodes) else {
            return;
        };
        let mut rows = nodes[table]["content"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let Some(columns) = rows.first().and_then(Columns::of) else {
            return;
        };
        let mut named = vec![false; self.facts.pulls.len()];
        for row in rows.iter_mut().skip(1) {
            let cell = &row["content"][columns.pull];
            let refs = Line::of(cell).refs(self.facts);
            for one in &refs {
                if let PullRef::Pull(at) = one {
                    named[*at] = true;
                }
            }
            if let ([PullRef::Pull(at)], Some(state)) = (refs.as_slice(), columns.state) {
                Self::state_of(row, state, &self.facts.pulls[*at]);
            }
        }
        for (at, pull) in self.facts.pulls.iter().enumerate() {
            if !named[at]
                && pull.mine
                && matches!(pull.state, PullState::Open | PullState::Merged { .. })
            {
                rows.push(self.row_of(&columns, pull));
            }
        }
        nodes[table]["content"] = Value::Array(rows);
    }

    fn state_of(row: &mut Value, state: usize, pull: &Pull) {
        let Some(cell) = row["content"].get_mut(state) else {
            return;
        };
        let existing = adf::plain(cell);
        if let Some(text) = StateCell::next(existing.trim(), pull) {
            cell["content"] = json!([Markdown::paragraph(&text)]);
        }
    }

    fn what(&self, pull: &Pull) -> String {
        let key = &pull.ticket;
        let title = pull.title.trim();
        let rest = title
            .strip_prefix(&format!("[{key}]"))
            .or_else(|| title.strip_prefix(&format!("{key}:")))
            .or_else(|| title.strip_prefix(key.as_str()))
            .unwrap_or(title)
            .trim();
        if !rest.is_empty() {
            return rest.to_string();
        }
        self.facts
            .part(key)
            .map_or_else(|| self.facts.title.clone(), |part| part.title.clone())
    }

    fn subtask(&self, pull: &Pull) -> String {
        match self.facts.part(&pull.ticket) {
            Some(part) => Markdown::link(&part.key, &part.url),
            None => Markdown::link(&self.facts.key, &self.facts.url),
        }
    }

    fn row_of(&self, columns: &Columns, pull: &Pull) -> Value {
        let cells: Vec<Value> = (0..columns.width)
            .map(|at| {
                let text = if Some(at) == columns.subtask {
                    self.subtask(pull)
                } else if Some(at) == columns.what {
                    self.what(pull)
                } else if at == columns.pull {
                    Markdown::link(&pull.name(), &pull.url)
                } else if Some(at) == columns.state {
                    StateCell::words_of(pull)
                } else {
                    String::new()
                };
                json!({"type": "tableCell", "content": [Markdown::paragraph(&text)]})
            })
            .collect();
        json!({"type": "tableRow", "content": cells})
    }
}
