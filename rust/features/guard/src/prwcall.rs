//! PR Watch's own command, `prw`, run only with the words of the kind's table.
use crate::kinds::Word;
use crate::limits::Limits;

const FLAGS: [&str; 1] = ["--state-dir"];

pub fn check(program: &str, args: &[String], limits: &Limits) -> Result<(), String> {
    if program.contains(['/', '\\']) && program != limits.prw {
        return Err(format!("run `prw`, not {program}"));
    }
    if let Some(flag) = args.iter().find(|arg| FLAGS.contains(&arg.as_str())) {
        return Err(format!("{flag} points prw at another state; leave it out"));
    }
    let Some(name) = args.first() else {
        return Err(format!("`prw` needs a word: {}", names(limits)));
    };
    let Some(word) = limits.spec.words.iter().find(|word| word.name == name) else {
        return Err(format!(
            "prw {name} is not a word of a {} session. Your words: {}",
            limits.spec.name,
            names(limits)
        ));
    };
    let form = args
        .get(1)
        .map(String::as_str)
        .filter(|arg| !arg.starts_with('-'))
        .unwrap_or("");
    // a word with no forms takes its own arguments after it; one with forms takes one of them first
    let has_forms = word.forms.iter().any(|form| !form.is_empty());
    if has_forms && !word.forms.contains(&form) {
        let forms: Vec<&str> = word
            .forms
            .iter()
            .copied()
            .filter(|form| !form.is_empty())
            .collect();
        return Err(format!("prw {name} takes {}", forms.join(", ")));
    }
    if word.name == "jira" {
        return jira(args, limits);
    }
    Ok(())
}

/// `prw jira comment|transition <KEY> ...`: only on the ticket, its story and the story's subtasks.
fn jira(args: &[String], limits: &Limits) -> Result<(), String> {
    let key = args.get(2).map_or("", String::as_str);
    if limits
        .jira_keys
        .iter()
        .any(|one| one.eq_ignore_ascii_case(key))
    {
        return Ok(());
    }
    Err(format!(
        "you may write to Jira only on {}, not on {}",
        limits.jira_keys.join(", "),
        if key.is_empty() {
            "a key it cannot read"
        } else {
            key
        }
    ))
}

fn names(limits: &Limits) -> String {
    limits
        .spec
        .words
        .iter()
        .map(|Word { name, .. }| *name)
        .collect::<Vec<_>>()
        .join(", ")
}
