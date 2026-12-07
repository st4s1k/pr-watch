use std::fmt::Write as _;
use std::fs;

use prw_types::failure::{usage, Reply};

use crate::{IssueXml, Word};

pub(crate) struct Render<'a> {
    pub file: &'a str,
}

impl Render<'_> {
    pub(crate) fn run(self, word: &Word) -> Reply {
        let (file, args) = (self.file, word.args());
        let export = fs::read_to_string(file).map_err(|why| usage(format!("{file}: {why}")))?;
        let it = IssueXml::of(&export).item();
        let value = |tag: &str| IssueXml::text(it.field(tag));
        let head: Vec<String> = ["key", "type", "status", "priority"]
            .iter()
            .map(|tag| value(tag))
            .filter(|text| !text.is_empty())
            .collect();
        let mut out = format!("{}\nsummary : {}\n", head.join(" | "), value("summary"));
        for tag in [
            "assignee",
            "reporter",
            "parent",
            "created",
            "updated",
            "resolution",
        ] {
            let shown = value(tag);
            if !shown.is_empty() && !shown.eq_ignore_ascii_case("unassigned") {
                let _ = writeln!(out, "{tag:<8}: {shown}");
            }
        }
        let subtasks = it.subtasks();
        if !subtasks.is_empty() {
            let _ = writeln!(out, "subtasks: {}", subtasks.join(", "));
        }
        let mut links = it.links();
        links.sort();
        links.dedup();
        if !links.is_empty() {
            let _ = writeln!(out, "links   : {}", links.join(", "));
        }
        let description = value("description");
        if !args.has("--no-desc") {
            let _ = writeln!(out, "\n{}", "-".repeat(72));
            if description.is_empty() {
                out.push_str("(The export has an empty description, a known export problem. Read the comments below,\n and ask for a new export before you quote the ticket.)\n");
            } else {
                let _ = writeln!(out, "{description}");
            }
        }
        let comments = it.comments();
        if (args.has("--comments") || description.is_empty()) && !comments.is_empty() {
            let _ = writeln!(out, "\n{}\nCOMMENTS ({})", "=".repeat(72), comments.len());
            for (author, created, body) in comments {
                let _ = writeln!(
                    out,
                    "\n--- {} · {}\n{}",
                    IssueXml::text(&author),
                    IssueXml::text(&created),
                    IssueXml::text(&body)
                );
            }
        }
        Ok(out)
    }
}
