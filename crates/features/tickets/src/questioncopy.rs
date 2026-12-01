use serde_json::Value;

use crate::question::Question;

const ELSE: &str = "Something else";
const NOTHING: &str = "Nothing: built as the ticket says.";

pub struct QuestionCopy<'a> {
    question: &'a Value,
}

impl<'a> QuestionCopy<'a> {
    pub fn of(question: &'a Value) -> Self {
        Self { question }
    }

    fn get(&self, name: &str) -> &str {
        self.question["parts"][name].as_str().unwrap_or("")
    }

    fn rules(&self) -> Vec<String> {
        self.question["parts"]["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| {
                format!(
                    "Rule: {} ({}): {}",
                    one["name"].as_str().unwrap_or(""),
                    one["link"].as_str().unwrap_or(""),
                    one["says"].as_str().unwrap_or("")
                )
            })
            .collect()
    }

    fn choices(&self) -> Vec<String> {
        self.question["parts"]["choices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .chain(std::iter::once(ELSE))
            .enumerate()
            .map(|(at, choice)| {
                let letter = char::from(b'a' + u8::try_from(at % 26).unwrap_or_default());
                format!("{letter}) {choice}")
            })
            .collect()
    }

    pub fn text(&self) -> String {
        let question = self.question;
        let blocks = Some(Question::blocks_of(question))
            .filter(|blocks| !blocks.is_empty())
            .unwrap_or(NOTHING);
        let mut lines = vec![
            format!(
                "Question {}/{} for the {}: {}",
                question["key"].as_str().unwrap_or(""),
                question["id"].as_str().unwrap_or(""),
                question["for"].as_str().unwrap_or("others"),
                self.get("title")
            ),
            format!("Why: {}", self.get("why")),
            format!("Case: {}", self.get("case")),
        ];
        lines.extend(self.rules());
        lines.push(format!("Today: {}", self.get("today")));
        lines.push("Choices:".into());
        lines.extend(self.choices());
        lines.push(format!(
            "Pick: {}, {}",
            self.get("pick"),
            self.get("pickWhy")
        ));
        lines.push(format!("Blocks: {blocks}"));
        lines.push(format!("Checked: {}", self.get("checked")));
        lines.join("\n")
    }
}
