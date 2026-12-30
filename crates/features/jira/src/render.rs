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
                let line = format!("{tag:<8}: {shown}\n");
                out.push_str(&line);
            }
        }
        let subtasks = it.subtasks();
        if !subtasks.is_empty() {
            out.push_str("subtasks: ");
            out.push_str(&subtasks.join(", "));
            out.push('\n');
        }
        let mut links = it.links();
        links.sort();
        links.dedup();
        if !links.is_empty() {
            out.push_str("links   : ");
            out.push_str(&links.join(", "));
            out.push('\n');
        }
        let description = value("description");
        out.push('\n');
        out.push_str(&"-".repeat(72));
        out.push('\n');
        if description.is_empty() {
            out.push_str("(The export has an empty description, a known export problem. Read the comments below,\n and ask for a new export before you quote the ticket.)\n");
        } else {
            out.push_str(&description);
            out.push('\n');
        }
        let comments = it.comments();
        if (args.has("--comments") || description.is_empty()) && !comments.is_empty() {
            let heading = format!("\n{}\nCOMMENTS ({})\n", "=".repeat(72), comments.len());
            out.push_str(&heading);
            for (author, created, body) in comments {
                let entry = format!(
                    "\n--- {} · {}\n{}\n",
                    IssueXml::text(&author),
                    IssueXml::text(&created),
                    IssueXml::text(&body)
                );
                out.push_str(&entry);
            }
        }
        Ok(out)
    }
}
