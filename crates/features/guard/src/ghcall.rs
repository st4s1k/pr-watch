//! gh: only the reads the kind may do. A merge, a review, a comment or any change through the API is PR Watch's.
use crate::limits::Limits;

/// The flags `gh pr edit` may carry: the description from a file, and the title.
const EDITS: [&str; 3] = ["--body-file", "-F", "--title"];

/// The reads that open a page in your browser with `--web` (`-w`), each with the one other short switch that may come
/// bundled before the `w` (`-cw`). Not `run list`: there `-w` is `--workflow`, a filter. A pass may show nothing on your
/// screen.
const PAGES: [(&str, &str); 10] = [
    ("pr view", "c"),
    ("pr diff", ""),
    ("pr checks", ""),
    ("pr list", "d"),
    ("pr ls", "d"),
    ("run view", "v"),
    ("repo view", ""),
    ("issue view", "c"),
    ("issue list", ""),
    ("issue ls", ""),
];

/// The call asks gh to open its page in your browser.
fn opens_page(line: &str, rest: &[String]) -> bool {
    let Some((_, bundled)) = PAGES.iter().find(|(read, _)| *read == line) else {
        return false;
    };
    rest.iter().any(|arg| {
        arg == "--web"
            || arg.starts_with("--web=")
            || arg == "-w"
            || (!bundled.is_empty() && *arg == format!("-{bundled}w"))
    })
}

/// A flag that adds a field, alone or with the field attached (`-ftitle=x`, `--field=a=b`): with GET a query
/// parameter, otherwise (gh then sends POST) a write.
fn is_field(arg: &str) -> bool {
    arg.starts_with("-f")
        || arg.starts_with("-F")
        || ["--field", "--raw-field"].iter().any(|flag| {
            arg.strip_prefix(flag)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('='))
        })
}

/// The method a `gh api` call names: `-X GET`, `-XGET`, `--method GET` or `--method=GET`. Some("") when the flag has no
/// word after it.
fn method(args: &[String]) -> Option<&str> {
    let mut words = args.iter().map(String::as_str);
    while let Some(arg) = words.next() {
        if arg == "-X" || arg == "--method" {
            return Some(words.next().unwrap_or_default());
        }
        if let Some(named) = arg
            .strip_prefix("--method=")
            .or_else(|| arg.strip_prefix("-X"))
        {
            return Some(named);
        }
    }
    None
}

/// `gh api`: a read. A GET is, with or without fields (they are query parameters); so is a search path with fields.
/// Another method, `--input`, a field on any other path (gh sends POST) and a mutation are not.
fn api(args: &[String]) -> Result<(), String> {
    let refuse = || {
        Err("gh api only reads for you: -X GET (or none), -f only with GET or on a search/ path; no other -X, --input or mutation".into())
    };
    if args
        .iter()
        .any(|arg| arg == "--input" || arg.contains("mutation"))
    {
        return refuse();
    }
    let fields = args.iter().any(|arg| is_field(arg));
    match method(args) {
        Some(named) if named.eq_ignore_ascii_case("GET") => Ok(()),
        Some(_) => refuse(),
        None if fields && !args.iter().any(|arg| arg.starts_with("search/")) => refuse(),
        None => Ok(()),
    }
}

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
    if opens_page(&line, args.get(2..).unwrap_or_default()) {
        return Err(format!(
            "gh {line} --web opens a page in your browser; read it here with gh {line} (add --json for fields)"
        ));
    }
    if line == "pr edit" {
        return edit(&args[2..], limits);
    }
    if args.first().is_some_and(|first| first == "api") {
        return api(args);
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
    limits.edited_body(
        rest.iter()
            .map(String::as_str)
            .find(|arg| !arg.starts_with('-')),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::opens_page;

    fn rest(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn a_read_with_web_opens_a_page_also_bundled_with_its_other_switch() {
        assert!(opens_page("pr view", &rest(&["7", "--web"])));
        assert!(opens_page("pr view", &rest(&["-w", "7"])));
        assert!(opens_page("pr view", &rest(&["7", "-cw"])));
        assert!(opens_page("run view", &rest(&["5", "-vw"])));
        assert!(!opens_page("pr view", &rest(&["7", "--json", "title"])));
    }

    #[test]
    fn a_workflow_filter_of_the_run_list_is_not_a_page() {
        assert!(!opens_page("run list", &rest(&["-w", "ci"])));
        assert!(!opens_page("pr merge", &rest(&["7", "--web"])));
    }
}
