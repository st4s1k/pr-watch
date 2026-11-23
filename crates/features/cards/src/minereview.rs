//! The Review row of an opened My PRs card as `prw` works it out: "Review", the criteria's count as the button that
//! opens it, What it did › at the right, and in the row the review's summary, the criteria, what the head fixed per
//! file, the facts line and the Settled fold. While a review runs it has no count and no body: its steps (the page
//! fills them: they follow the stream) and the facts line. The row's own fold is kept as `review`, what it fixed as
//! `fixed <head>`, so a card is as you left it after a restart and on the phone. The template (`mine_review.html`)
//! writes it out, as the page's `mineParts.reviewRow` and `findingsUi.review` did.
use serde_json::{json, Value};

use crate::minecriteria::Criteria;
use crate::mineentry::{list, text, truthy, Entry};
use crate::minefacts::Facts;
use crate::minesettled::SettledFold;
use crate::reviewrun::ReviewRun;

pub struct MineReview;

impl MineReview {
    /// The Review row of one entry of `myPrs` at `now`; null when nothing is drawn: no review running, nothing to
    /// say. `kept` gives what you left kept by its key ("orders#12 review"); `answer` is the status.
    pub fn json(
        pr: &Value,
        answer: &Value,
        now: i64,
        kept: &dyn Fn(&str) -> Option<Value>,
    ) -> Value {
        let entry = Entry(pr);
        let key = format!(
            "{}#{}",
            text(&pr["repo"]),
            crate::mineitems::js_string(&pr["number"])
        );
        let facts = Facts::of(pr, answer, now);
        if facts.running() {
            return json!({
                "running": true, "shown": {"mac": true, "phone": true}, "facts": facts.json(),
                "steps": ReviewRun::steps(pr, now), "presses": ReviewRun::presses(pr, true),
                "session": ReviewRun::session(pr),
            });
        }
        let review = &pr["review"];
        let (summary, criteria) = (text(&review["summary"]), Criteria::of(review));
        let (criteria_json, fixed) = (criteria.json(&key), fixed(&entry, &key, kept));
        let (facts_json, settled) = (facts.json(), SettledFold::json(pr, &key, now, kept));
        let bare =
            summary.is_empty() && criteria_json.is_null() && fixed.is_null() && settled.is_null();
        let shown = |line: &str| !bare || facts_json[line]["mode"] != "none";
        let (mac, phone) = (shown("mac"), shown("phone"));
        if !mac && !phone {
            return Value::Null;
        }
        let count = criteria.count();
        let open = kept(&format!("{key} review")).is_some_and(|said| truthy(&said));
        json!({
            "running": false, "shown": {"mac": mac, "phone": phone},
            "count": if count.is_empty() { "Summary" } else { count.as_str() },
            "open": open, "did": facts.ran(), "summary": summary, "criteria": criteria_json, "fixed": fixed,
            "facts": facts_json, "settled": settled,
        })
    }
}

/// What the head fixed since the last review, per file; null when it fixed nothing or has no earlier head. Kept by
/// `fixed <head>`, so a new head starts folded.
fn fixed(pr: &Entry, key: &str, kept: &dyn Fn(&str) -> Option<Value>) -> Value {
    let review = &pr["review"];
    let all = match truthy(&review["previousHead"]) {
        true => list(&review["fixed"]),
        false => &[],
    };
    if all.is_empty() {
        return Value::Null;
    }
    let place = |item: &Value| match text(&item["where"]) {
        "" => text(&item["file"]).to_string(),
        said => format!("@{said}"),
    };
    let mut files: Vec<String> = Vec::new();
    for item in all {
        let at = place(item);
        if !files.contains(&at) {
            files.push(at);
        }
    }
    let url = text(&pr["url"]);
    let each: Vec<Value> = files
        .iter()
        .map(|file| {
            let items: Vec<&Value> = all.iter().filter(|item| place(item) == *file).collect();
            let first = items[0];
            json!({"head": file_head(file, first, url), "items": items.iter().map(|item| fix_json(item)).collect::<Vec<_>>()})
        })
        .collect();
    let head = text(&review["head"]);
    let part = format!("fixed {head}");
    let since: String = text(&review["previousHead"]).chars().take(7).collect();
    json!({
        "summary": format!("Fixed since {since}: {}", all.len()), "part": part,
        "open": kept(&format!("{key} {part}")).is_some_and(|said| truthy(&said)), "files": each,
    })
}

/// The file's line above its fixes: the PR itself, or the folder before the name, linking to the file.
fn file_head(file: &str, item: &Value, url: &str) -> Value {
    if let Some(about) = file.strip_prefix('@') {
        return json!({"kind": "pr", "text": format!("The PR {about}"), "url": url});
    }
    if file.is_empty() {
        return json!({"kind": "bare", "text": "The PR"});
    }
    let link = match text(&item["link"]) {
        "" => url.to_string(),
        full => without_line(full).to_string(),
    };
    let cut = file.rfind('/').map_or(0, |at| at + 1);
    json!({"kind": "file", "dir": &file[..cut], "name": &file[cut..], "url": link, "title": file})
}

/// A link to a line without its `#L<n>`.
fn without_line(link: &str) -> &str {
    match link.rfind("#L") {
        Some(at)
            if !link[at + 2..].is_empty() && link[at + 2..].chars().all(|c| c.is_ascii_digit()) =>
        {
            &link[..at]
        }
        _ => link,
    }
}

/// One fixed finding: its line number as a link when it has one, its problem.
fn fix_json(item: &Value) -> Value {
    let line = match truthy(&item["line"]) {
        true => crate::mineitems::js_string(&item["line"]),
        false => String::new(),
    };
    json!({"line": line, "url": text(&item["link"]), "problem": text(&item["problem"])})
}
