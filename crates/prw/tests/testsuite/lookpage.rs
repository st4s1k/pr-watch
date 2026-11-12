//! The reading behind `page_rules.rs`'s checks of the look page, `dev/specs/design-system.md` (DECISIONS, "The app's
//! look has one page of rules"). Each function reads a text it is given and names what breaks a rule: a title with
//! no entry, an action on a closed row, a button whose look does not follow its weight, a dialog's main button
//! that is not the last. No file is read here.

/// Every text between two double quotes of the page: the titles it indexes.
pub fn titles(page: &str) -> Vec<String> {
    page.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

/// How many DECISIONS entries have this title: a line that starts `- **`, then the title (quotes dropped), then no
/// letter or digit. A `(Retired …)` heading starts with other words, so it counts as none.
pub fn headings(decisions: &str, title: &str) -> usize {
    decisions
        .lines()
        .filter_map(|line| line.strip_prefix("- **"))
        .filter(|rest| {
            let plain = rest.replace('"', "");
            plain
                .strip_prefix(title)
                .is_some_and(|after| !after.chars().next().is_some_and(char::is_alphanumeric))
        })
        .count()
}

/// True when a first reader's text names the look page, by its path from the tools' folder.
pub fn names_the_page(text: &str, page: &str) -> bool {
    text.contains(page)
}

/// The text up to the next double quote, its `${…}` pieces dropped (a piece may hold quotes of its own).
fn quoted(text: &str) -> String {
    let mut kept = String::new();
    let mut depth = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '$' if chars.peek() == Some(&'{') => {
                chars.next();
                depth += 1;
            }
            '{' if depth > 0 => depth += 1,
            '}' if depth > 0 => depth -= 1,
            '"' if depth == 0 => break,
            _ if depth == 0 => kept.push(c),
            _ => {}
        }
    }
    kept.trim().to_string()
}

/// The classes of each button that holds `needle`: the `class="…"` of the last `<button` before it. A class the
/// source passes in as an argument is read after each `class_from` instead. `moved` when the needle is gone.
pub fn classes(source: &str, needle: &str, class_from: Option<&str>) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in source.match_indices(needle) {
        let Some(button) = source[..at].rfind("<button") else {
            continue;
        };
        let class = source[button..]
            .split_once("class=\"")
            .map(|(_, rest)| quoted(rest))
            .unwrap_or_default();
        match class_from {
            Some(call) if class.is_empty() => {
                found.extend(
                    source
                        .match_indices(call)
                        .map(|(i, _)| quoted(&source[i + call.len()..])),
                );
            }
            _ => found.push(class),
        }
    }
    if found.is_empty() {
        found.push("moved".to_string());
    }
    found
}

/// The label of each button that holds `needle`: the text between the last `>` and the next `</button>`. A label
/// the source passes in as an argument (`${…}`) is read after each `call` instead: its second quoted text.
pub fn label(source: &str, needle: &str, call: Option<&str>) -> Vec<String> {
    let mut found = Vec::new();
    for (at, _) in source.match_indices(needle) {
        let Some(end) = source[at..].find("</button>").map(|n| at + n) else {
            continue;
        };
        let start = source[..end].rfind('>').map_or(0, |gt| gt + 1);
        let drawn = source[start..end].trim();
        match call {
            Some(call) if drawn.starts_with("${") => found.extend(passed_labels(source, call)),
            _ => found.push(drawn.to_string()),
        }
    }
    found
}

/// The label each `call` passes: the quoted text right after its class, as in `resume(pr, "linkbtn", "Go first")`.
fn passed_labels(source: &str, call: &str) -> Vec<String> {
    source
        .match_indices(call)
        .filter_map(|(at, _)| {
            let (_class, rest) = source[at + call.len()..].split_once('"')?;
            Some(quoted(rest.strip_prefix(", \"")?))
        })
        .collect()
}

/// True when a bar's labels hold both Stop and Resume: they share one slot.
pub fn stop_beside_resume(labels: &[String]) -> bool {
    let holds = |word: &str| labels.iter().any(|label| label.contains(word));
    holds("Stop") && holds("Resume")
}

/// What breaks the look by weight in one view's bar: a button is a blue word, red, the Stages box or the one
/// filled box.
pub fn bar_faults(view: &str, classes: &[String]) -> Vec<String> {
    let mut faults = Vec::new();
    let mut filled = 0;
    for class in classes {
        let has = |word: &str| class.split_whitespace().any(|c| c == word);
        if class == "moved" {
            faults.push(format!(
                "{view}: its source moved: point the row at its new file"
            ));
        } else if !["linkbtn", "danger", "stages", "primary"]
            .into_iter()
            .any(has)
        {
            faults.push(format!("{view}: a plain box (class \"{class}\")"));
        }
        if has("primary") {
            filled += 1;
            if filled == 2 {
                faults.push(format!("{view}: a second filled box"));
            }
        }
    }
    faults
}

/// The top-level `{…}` objects of a list literal, read from just after its `[` up to its matching `]`.
fn objects(list: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (i, c) in list.char_indices() {
        match c {
            '{' | '(' | '[' => {
                if depth == 0 && c == '{' {
                    start = i;
                }
                depth += 1;
            }
            ']' if depth == 0 => break,
            '}' | ')' | ']' => {
                depth -= 1;
                if depth == 0 && c == '}' {
                    found.push(&list[start..=i]);
                }
            }
            _ => {}
        }
    }
    found
}

/// What breaks a dialog's foot in one file: the main button (primary, else the red one) is the last, at the right.
pub fn foot_faults(name: &str, source: &str) -> Vec<String> {
    let mut faults = Vec::new();
    for opener in ["buttons: [", "buttons = ["] {
        for (at, _) in source.match_indices(opener) {
            let list = objects(&source[at + opener.len()..]);
            let last = list.len().saturating_sub(1);
            let early = |mark: &str| list.iter().take(last).any(|o| o.contains(mark));
            let primary = list.iter().any(|o| o.contains("primary: true"));
            if early("primary: true") || (!primary && early("danger: true")) {
                let line = source[..at].matches('\n').count() + 1;
                faults.push(format!(
                    "{name}:{line}: a dialog's main button is not the last"
                ));
            }
        }
    }
    faults
}

/// What a closed My PRs row holds beyond the row itself (its caret) and its two links, the PR's number and the
/// fact's: a folded row carries no action.
pub fn row_faults(template: &str) -> Vec<String> {
    let row = template.find("<div class=\"top\">").and_then(|start| {
        let time = start + template[start..].find("<div class=\"ptime\">")?;
        let end = template[time..]
            .find('\n')
            .map_or(template.len(), |n| time + n);
        Some(&template[start..end])
    });
    let Some(row) = row else {
        return vec!["the closed row moved: point row_faults at it".to_string()];
    };
    let tags = |open: &str| -> Vec<&str> {
        row.match_indices(open)
            .map(|(at, _)| row[at..].split('>').next().unwrap_or_default())
            .collect()
    };
    let mut faults = Vec::new();
    for (i, tag) in tags("<button").into_iter().enumerate() {
        if i > 0 || !tag.starts_with("<button class=\"caret\"") {
            faults.push(format!("a button on the closed row: {tag}>"));
        }
    }
    for open in ["<input", "<select"] {
        faults.extend(
            tags(open)
                .into_iter()
                .map(|tag| format!("a control on the closed row: {tag}>")),
        );
    }
    for tag in tags("<a ") {
        if !tag.contains("class=\"pnum\"") && !tag.contains("href=\"{{ card.fact.link }}\"") {
            faults.push(format!("a link on the closed row: {tag}>"));
        }
    }
    faults
}
