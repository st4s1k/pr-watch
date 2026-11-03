//! gh: only the reads the kind may do. A merge, a review, a comment or any change through the API is PR Watch's.
use crate::limits::Limits;

/// The flags `gh pr edit` may carry: the description from a file, and the title.
const EDITS: [&str; 3] = ["--body-file", "-F", "--title"];

const SENDS: [&str; 6] = ["-f", "-F", "--field", "--raw-field", "--input", "-X"];

pub fn check(args: &[String], limits: &Limits) -> Result<(), String> {
    let line = args
        .iter()
        .take(2)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    if line.starts_with("pr merge") || line.starts_with("pr review") {
        return Err("PR Watch merges and reviews, you do not".into());
    }
    let allowed = limits
        .spec
        .gh
        .iter()
        .any(|read| line == *read || (*read == "api" && line.starts_with("api")));
    if !allowed {
        return Err(format!(
            "gh {line} is not one of your reads. You may run: gh {}",
            limits.spec.gh.join(", gh ")
        ));
    }
    if line == "pr edit" {
        return edit(&args[2..], limits);
    }
    if args.first().is_some_and(|first| first == "api") {
        let writes = args.iter().any(|arg| {
            SENDS.contains(&arg.as_str())
                || arg.starts_with("--method")
                || arg.starts_with("-X")
                || arg.contains("mutation")
        });
        if writes {
            return Err("gh api only reads for you: no -X, -f, -F, --input or mutation".into());
        }
    }
    Ok(())
}

/// `gh pr edit <pr> --body-file <file> | --title <text>`: the description or the title, never the base or anything else.
fn edit(rest: &[String], limits: &Limits) -> Result<(), String> {
    let flags: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .filter(|arg| arg.starts_with('-'))
        .collect();
    let others: Vec<&&str> = flags
        .iter()
        .filter(|flag| !EDITS.contains(&flag.split('=').next().unwrap_or_default()))
        .collect();
    if flags.is_empty() || !others.is_empty() {
        return Err("gh pr edit may only change the description (--body-file <file>) or the title (--title <text>)".into());
    }
    limits.edited_body();
    Ok(())
}
