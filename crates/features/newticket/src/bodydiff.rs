use serde_json::{json, Value};
use similar::{ChangeTag, DiffTag, TextDiff};
use std::fmt::Write as _;

const REWORDED: f32 = 0.5;
const CONTEXT: usize = 1;
const FOLDS_AT: usize = 2;

#[derive(Default)]
struct Counts {
    added: usize,
    changed: usize,
    removed: usize,
    unchanged: usize,
}

enum Run<'t> {
    Same(&'t [&'t str]),
    Change(&'t [&'t str], &'t [&'t str]),
}

pub struct BodyDiff {
    before: String,
    after: String,
}

impl BodyDiff {
    pub fn new(before: &str, after: &str) -> Self {
        Self {
            before: Self::normal(before),
            after: Self::normal(after),
        }
    }

    fn normal(text: &str) -> String {
        let text = text.replace("\r\n", "\n");
        match text.trim_end() {
            "" => String::new(),
            kept => format!("{kept}\n"),
        }
    }

    fn lines<'t>(text: &[&'t str]) -> Vec<&'t str> {
        text.iter()
            .map(|line| line.trim_end_matches('\n'))
            .collect()
    }

    pub fn value(&self) -> Value {
        let diff = TextDiff::from_lines(&self.before, &self.after);
        let (old, new) = (
            Self::lines(diff.old_slices()),
            Self::lines(diff.new_slices()),
        );
        let runs: Vec<Run> = diff
            .ops()
            .iter()
            .map(|op| {
                let (tag, from, to) = op.as_tag_tuple();
                match tag {
                    DiffTag::Equal => Run::Same(&old[from]),
                    _ => Run::Change(&old[from], &new[to]),
                }
            })
            .collect();
        let (mut rows, mut counts) = (Vec::new(), Counts::default());
        for (at, run) in runs.iter().enumerate() {
            match run {
                Run::Same(lines) => {
                    counts.unchanged += lines.len();
                    let before = if at == 0 { 0 } else { CONTEXT };
                    let after = if at + 1 == runs.len() { 0 } else { CONTEXT };
                    Self::same(lines, before, after, &mut rows);
                }
                Run::Change(old, new) => Self::change(old, new, &mut rows, &mut counts),
            }
        }
        let same = counts.added + counts.changed + counts.removed == 0;
        if same {
            rows.clear();
        }
        json!({"head": Self::head(&counts), "same": same, "rows": rows})
    }

    fn head(counts: &Counts) -> String {
        let mut said: Vec<String> = [
            (counts.added, "added"),
            (counts.changed, "changed"),
            (counts.removed, "removed"),
        ]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"))
        .collect();
        if said.is_empty() {
            return "Description · no change".into();
        }
        let mut head = format!("Description · {}", said.remove(0));
        for rest in said {
            let _ = write!(head, ", {rest}");
        }
        match counts.unchanged {
            0 => {}
            1 => head.push_str(" · 1 line unchanged"),
            many => {
                let _ = write!(head, " · {many} lines unchanged");
            }
        }
        head
    }

    fn same(lines: &[&str], before: usize, after: usize, rows: &mut Vec<Value>) {
        let hidden = lines.len().saturating_sub(before + after);
        let context = |line: &&str| json!({"kind": "context", "text": line});
        if hidden < FOLDS_AT {
            rows.extend(lines.iter().map(context));
            return;
        }
        rows.extend(lines[..before].iter().map(context));
        rows.push(
            json!({"kind": "fold", "n": hidden, "text": format!("{hidden} lines unchanged"),
            "lines": &lines[before..lines.len() - after]}),
        );
        rows.extend(lines[lines.len() - after..].iter().map(context));
    }

    fn change(old: &[&str], new: &[&str], rows: &mut Vec<Value>, counts: &mut Counts) {
        let mut next = 0;
        for line in old {
            let alike = (next..new.len())
                .map(|at| (at, TextDiff::from_chars(*line, new[at]).ratio()))
                .filter(|(_, ratio)| *ratio >= REWORDED)
                .fold(None, |best: Option<(usize, f32)>, found| match best {
                    Some(held) if held.1 >= found.1 => Some(held),
                    _ => Some(found),
                });
            let Some((at, _)) = alike else {
                rows.push(Self::row("removed", vec![Self::piece(line, false)]));
                counts.removed += 1;
                continue;
            };
            for line in &new[next..at] {
                rows.push(Self::row("added", vec![Self::piece(line, false)]));
                counts.added += 1;
            }
            let (gone, came) = Self::words(line, new[at]);
            rows.push(Self::row("removed", gone));
            rows.push(Self::row("added", came));
            counts.changed += 1;
            next = at + 1;
        }
        for line in &new[next..] {
            rows.push(Self::row("added", vec![Self::piece(line, false)]));
            counts.added += 1;
        }
    }

    fn words(old: &str, new: &str) -> (Vec<Value>, Vec<Value>) {
        let diff = TextDiff::from_words(old, new);
        let (mut gone, mut came) = (Vec::new(), Vec::new());
        for change in diff.iter_all_changes() {
            let (text, tag) = (change.value(), change.tag());
            if tag != ChangeTag::Insert {
                Self::push(&mut gone, text, tag == ChangeTag::Delete);
            }
            if tag != ChangeTag::Delete {
                Self::push(&mut came, text, tag == ChangeTag::Insert);
            }
        }
        (gone, came)
    }

    fn push(side: &mut Vec<Value>, text: &str, marked: bool) {
        match side.last_mut().filter(|last| last["marked"] == marked) {
            Some(last) => {
                let joined = format!("{}{text}", last["text"].as_str().unwrap_or(""));
                last["text"] = json!(joined);
            }
            None => side.push(Self::piece(text, marked)),
        }
    }

    fn piece(text: &str, marked: bool) -> Value {
        json!({"text": text, "marked": marked})
    }

    fn row(kind: &str, parts: Vec<Value>) -> Value {
        json!({"kind": kind, "parts": parts})
    }
}

#[cfg(test)]
#[path = "tests/bodydiff.rs"]
mod tests;
