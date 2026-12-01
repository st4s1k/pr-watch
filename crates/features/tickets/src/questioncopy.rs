use prw_core::html::Html;
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::codenames;
use crate::question::Question;

const ELSE: &str = "Something else";
const NOTHING: &str = "Nothing: built as the ticket says.";

struct Rule<'a> {
    name: &'a str,
    link: &'a str,
    says: &'a str,
}

struct Parts<'a> {
    key: &'a str,
    text: &'a Value,
    rules: Vec<Rule<'a>>,
    choices: Vec<String>,
}

impl<'a> Parts<'a> {
    fn of(question: &'a Value) -> Self {
        let text = &question["parts"];
        let rules = text["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|one| Rule {
                name: one["name"].as_str().unwrap_or(""),
                link: one["link"].as_str().unwrap_or(""),
                says: one["says"].as_str().unwrap_or(""),
            })
            .collect();
        let given = text["choices"].as_array().into_iter().flatten();
        let choices = given
            .filter_map(Value::as_str)
            .chain(std::iter::once(ELSE))
            .enumerate()
            .map(|(at, choice)| {
                format!(
                    "{}) {choice}",
                    char::from(b'a' + u8::try_from(at % 26).unwrap_or_default())
                )
            })
            .collect();
        Parts {
            key: question["key"].as_str().unwrap_or(""),
            text,
            rules,
            choices,
        }
    }

    fn get(&self, name: &str) -> &str {
        self.text[name].as_str().unwrap_or("")
    }

    fn pick(&self) -> String {
        format!("{}, {}", self.get("pick"), self.get("pickWhy"))
    }

    fn items(&self, says: fn(&str) -> String) -> String {
        self.rules.iter().fold(String::new(), |mut out, rule| {
            let _ = write!(
                out,
                "<li><a href=\"{}\">{}</a>: {}</li>",
                Html::escape(rule.link),
                Html::escape(rule.name),
                says(rule.says)
            );
            out
        })
    }
}

fn short(parts: &Parts) -> Value {
    let (mark, rich) = (codenames::plain, codenames::html);
    let rules = parts
        .rules
        .iter()
        .map(|rule| format!("- {} ({}): {}", rule.name, rule.link, mark(rule.says)));
    let mut plain = vec![
        format!("{}: {}", parts.key, mark(parts.get("title"))),
        mark(parts.get("why")),
        mark(parts.get("case")),
    ];
    plain.extend(rules);
    plain.push(format!("Today: {}", mark(parts.get("today"))));
    plain.extend([String::new(), "Which one?".into()]);
    plain.extend(parts.choices.iter().map(|choice| mark(choice)));
    plain.extend([String::new(), format!("My pick is {}", mark(&parts.pick()))]);
    let choices: String = parts.choices.iter().fold(String::new(), |mut out, choice| {
        let _ = write!(out, "{}<br>", rich(choice));
        out
    });
    let html = format!(
        "<b>{}: {}</b><br>{}<br>{}<br><ul>{}</ul>Today: {}<br><br>Which one?<br>{choices}<br>My pick is {}",
        Html::escape(parts.key),
        rich(parts.get("title")),
        rich(parts.get("why")),
        rich(parts.get("case")),
        parts.items(rich),
        rich(parts.get("today")),
        rich(&parts.pick()),
    );
    json!({"plain": plain.join("\n"), "html": html})
}

fn whole(question: &Value, parts: &Parts, site: &str) -> Value {
    let waits = Some(Question::blocks_of(question))
        .filter(|blocks| !blocks.is_empty())
        .unwrap_or(NOTHING);
    let head = format!(
        "Question for the {}: {}",
        question["for"].as_str().unwrap_or(""),
        parts.get("title")
    );
    let url =
        (!site.is_empty()).then(|| format!("{}/browse/{}", site.trim_end_matches('/'), parts.key));
    let (link, anchor) = match &url {
        Some(url) => (
            format!("[{}|{url}]", parts.key),
            format!(
                "<a href=\"{}\">{}</a>",
                Html::escape(url),
                Html::escape(parts.key)
            ),
        ),
        None => (parts.key.to_string(), Html::escape(parts.key)),
    };
    let mut plain = vec![format!("*{head}* ({link})"), parts.get("why").into()];
    let mut html = format!(
        "<b>{}</b> ({anchor})<br>{}<br>",
        Html::escape(&head),
        Html::escape(parts.get("why"))
    );
    let lines = |lines: &[&str]| -> String {
        lines.iter().fold(String::new(), |mut out, line| {
            let _ = write!(out, "{}<br>", Html::escape(line));
            out
        })
    };
    let choices: Vec<&str> = parts.choices.iter().map(String::as_str).collect();
    let pick = parts.pick();
    let sections: [(&str, Option<Vec<&str>>); 7] = [
        ("The case", Some(vec![parts.get("case")])),
        ("What the rules say", None),
        ("What the code does today", Some(vec![parts.get("today")])),
        ("The choices", Some(choices)),
        ("Our pick", Some(vec![pick.as_str()])),
        ("Waits on this", Some(vec![waits])),
        ("Already checked", Some(vec![parts.get("checked")])),
    ];
    for (name, body) in sections {
        plain.extend([String::new(), format!("*{name}*")]);
        let _ = write!(html, "<br><b>{}</b><br>", Html::escape(name));
        match body {
            Some(body) => {
                plain.extend(body.iter().map(|line| line.to_string()));
                html.push_str(&lines(&body));
            }
            None => {
                plain.extend(
                    parts
                        .rules
                        .iter()
                        .map(|rule| format!("* [{}|{}]: {}", rule.name, rule.link, rule.says)),
                );
                let _ = write!(html, "<ul>{}</ul>", parts.items(Html::escape));
            }
        }
    }
    json!({"plain": plain.join("\n"), "html": html})
}

pub fn copies(question: &Value, site: &str) -> Value {
    let parts = Parts::of(question);
    json!({"text": short(&parts), "jira": whole(question, &parts, site)})
}
