//! What each row of an opened My PRs card opens to, worked out as data: the finding in full with its debate, owner,
//! replies, place, mark and fix; the comment in full with its replies and the reply to post; the call row's open
//! comments; and, from their own modules, a failing check (`minecheck`), a handed change (`minehanded`), the conflict
//! and behind lines (`minebehind`), a wait (`minewait`) and Merge's line. The template (`mine_body.html`) writes them
//! out, as the page's `findingsUi.finding` and `teamUi.one` did: nothing here is HTML. A fold of a body is kept like a
//! row, as `fix <head> <id>`, so one review's close is not the next review's.
use serde_json::{json, Value};

use crate::minebehind::BehindBody;
use crate::minecheck::CheckBody;
use crate::mineentry::{list, said, text, truthy, Entry};
use crate::minefold::SESSION_CALL;
use crate::minehanded::HandedBody;
use crate::mineitems::{js_string, MineItems};
use crate::mineownerline::OwnerLine;
use crate::minereplies::Replies;
use crate::minewait::WaitBody;

/// The marks a finding's box always lists, after "Open" (a call also takes either side's fix).
const FINDING_MARKS: [(&str, &str); 3] = [
    ("done", "Done"),
    ("not relevant", "Not relevant"),
    ("left as is", "Left as is"),
];
/// A teammate's comment is marked here only: nothing changes on GitHub.
const COMMENT_MARKS: [(&str, &str); 4] = [
    ("", "Mark"),
    ("done", "Done"),
    ("not relevant", "Not relevant"),
    ("left as is", "Left as is"),
];
/// Where a comment with no line is, by its kind.
const ON_NO_LINE: [(&str, &str); 2] = [
    ("conversation", "in the conversation"),
    ("review", "in a review"),
];
/// A session's word on a comment: its kind in the look's class.
const SAID: [(&str, &str); 3] = [
    ("fixed", "fixed"),
    ("your call", "call"),
    ("not changed", "unchanged"),
];

/// The rows' bodies of one entry of `myPrs` at `now`; `kept` gives what you left kept by its key ("orders#12 fix f1").
struct Opens<'a> {
    pr: Entry<'a>,
    key: String,
    now: i64,
    kept: &'a dyn Fn(&str) -> Option<Value>,
}

/// The fold with each row carrying what it opens to as `opens`.
pub fn opened(
    mut fold: Value,
    pr: &Value,
    answer: &Value,
    now: i64,
    kept: &dyn Fn(&str) -> Option<Value>,
) -> Value {
    if fold.is_null() {
        return fold;
    }
    let opens = Opens::of(pr, now, kept);
    let fill = |rows: Option<&mut Value>| {
        for row in rows.and_then(Value::as_array_mut).into_iter().flatten() {
            let id = text(&row["id"]).to_string();
            let body = match text(&row["kind"]) {
                "finding" => opens.finding(&id),
                "comment" => opens.comment(&id),
                "ended" => opens.ended(),
                SESSION_CALL => opens.session_call(),
                "check" => CheckBody::of(opens.pr.0, &opens.key, now, kept).json(&id),
                "change" => HandedBody::json(opens.pr.0, &opens.key, &id, now, kept),
                kind @ ("conflict" | "behind") => {
                    BehindBody::of(opens.pr.0, answer, now, kept).json(kind)
                }
                "wait" | "go" | "afterClosed" => WaitBody::json(opens.pr.0, &opens.key, now),
                "merge" => json!({"kind": "merge", "line": opens.merge()}),
                _ => Value::Null,
            };
            row["opens"] = body;
        }
    };
    fill(fold.get_mut("rows"));
    fill(fold.get_mut("soft").and_then(|soft| soft.get_mut("rows")));
    fold
}

/// What a settled row of the Review row's Settled fold opens to: a finding's account, a comment in full or a change.
pub(crate) fn settled_body(
    pr: &Value,
    now: i64,
    kept: &dyn Fn(&str) -> Option<Value>,
    kind: &str,
    id: &str,
) -> Value {
    let opens = Opens::of(pr, now, kept);
    match kind {
        "finding" => opens.settled_finding(id),
        "comment" => opens.comment(id),
        "change" => HandedBody::json(pr, &opens.key, id, now, kept),
        _ => Value::Null,
    }
}

/// A mark that says the finding is dealt with: its settle line is green.
const FIXED: [&str; 3] = ["fixed", "done", "fixed locally"];

/// A box's choices as the page's picker holds them, in one string for its `data-choices`.
fn choices(list: &[(&str, String)]) -> String {
    let each: Vec<Value> = list
        .iter()
        .map(|(value, label)| json!({"value": value, "label": label}))
        .collect();
    serde_json::to_string(&each).unwrap_or_default()
}

impl<'a> Opens<'a> {
    fn of(pr: &'a Value, now: i64, kept: &'a dyn Fn(&str) -> Option<Value>) -> Opens<'a> {
        Opens {
            pr: Entry(pr),
            key: format!("{}#{}", text(&pr["repo"]), js_string(&pr["number"])),
            now,
            kept,
        }
    }

    fn repo(&self) -> &str {
        text(&self.pr["repo"])
    }

    /// "finding-orders-12-f1": the id a link to the item goes to.
    fn dom(&self, kind: &str, id: &str) -> String {
        format!(
            "{kind}-{}-{}-{id}",
            self.repo(),
            js_string(&self.pr["number"])
        )
    }

    fn finding(&self, id: &str) -> Value {
        let found = list(&self.pr["review"]["findings"]).iter();
        let Some(f) = found.into_iter().find(|f| js_string(&f["id"]) == id) else {
            return Value::Null;
        };
        let settle = &self.pr["settle"]["findings"][id];
        let call = settle["kind"] == "call";
        let tell = &self.pr["thread"]["tell"];
        let name = match text(&tell["name"]) {
            "" => "your session",
            named => named,
        };
        let told = truthy(&self.pr["thread"]["told"][id]);
        let settled = truthy(settle).then(|| {
            let by = json!({"id": text(&tell["session"]), "name": name,
                "link": truthy(&tell["name"]) && truthy(&tell["session"])});
            json!({"kind": text(&settle["kind"]), "text": text(&settle["text"]), "call": call, "by": by,
                "review": text(&settle["review"]), "session": text(&settle["session"])})
        });
        let why = if truthy(settle) { "" } else { text(&f["why"]) };
        json!({
            "kind": "finding", "id": id, "dom": self.dom("finding", id), "side": self.dom("fside", id),
            "problem": text(&f["problem"]), "settle": settled, "why": why,
            "owner": OwnerLine::of(self.pr.0, self.now).json(id),
            "thread": Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
            "place": self.finding_place(f), "send": !call && !truthy(&f["mark"]) && !told,
            "mark": self.finding_mark(call, name, ""), "fix": self.fix(f, id, call),
            "asked": self.asked(id),
        })
    }

    /// A settled finding opened: what it found, how it was settled (green when dealt with), where, its replies behind
    /// a fold kept as `replies <id>`, then its mark box and Copy as prompt.
    fn settled_finding(&self, id: &str) -> Value {
        let found = list(&self.pr["review"]["findings"]).iter();
        let Some(f) = found.into_iter().find(|f| js_string(&f["id"]) == id) else {
            return Value::Null;
        };
        let settle = &self.pr["settle"]["findings"][id];
        let (mark, why) = (text(&f["mark"]), text(&f["why"]));
        let said = [text(&settle["text"]), why]
            .into_iter()
            .find(|words| !words.is_empty());
        let how = said.map_or_else(|| format!("Marked {mark}"), str::to_string);
        let name = match text(&self.pr["thread"]["tell"]["name"]) {
            "" => "your session",
            named => named,
        };
        let count = list(&self.pr["thread"]["threads"][id]).len();
        let part = format!("replies {id}");
        let held = (self.kept)(&format!("{} {part}", self.key));
        let replies = (count > 0).then(|| {
            let word = if count == 1 { "reply" } else { "replies" };
            json!({"summary": format!("{count} {word}"), "key": format!("{} {id}", self.key), "part": part,
                "open": held.is_some_and(|said| truthy(&said)),
                "thread": Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0)})
        });
        json!({
            "kind": "settledfinding", "id": id, "dom": self.dom("finding", id), "side": self.dom("fside", id),
            "problem": text(&f["problem"]), "how": how, "fixed": FIXED.contains(&mark),
            "place": self.finding_place(f), "replies": replies,
            "mark": self.finding_mark(settle["kind"] == "call", name, mark),
        })
    }

    /// Where in full, on GitHub: the file and line, or the PR for a finding about its description.
    fn finding_place(&self, f: &Value) -> Value {
        let url = &self.pr["url"];
        if truthy(&f["where"]) || !truthy(&f["file"]) {
            let said = if truthy(&f["where"]) {
                text(&f["where"])
            } else {
                "the PR"
            };
            return json!({"url": text(url), "title": "The PR on GitHub", "text": said});
        }
        let (file, line) = (text(&f["file"]), js_string(&f["line"]));
        let at = |sep: &str| match truthy(&f["line"]) {
            true => format!("{sep}{line}"),
            false => String::new(),
        };
        let link = if truthy(&f["link"]) { &f["link"] } else { url };
        let title = match truthy(&f["line"]) {
            true => format!("{file}, line {line}, on GitHub at the head reviewed"),
            false => file.to_string(),
        };
        json!({"url": text(link), "title": title, "text": format!("{file}{}", at(":"))})
    }

    /// The finding's box: open (or your call, which also takes either side's fix), then the marks; a mark the box does
    /// not always list (fixed locally) is listed too, once the finding holds it. `held` is the finding's mark.
    fn finding_mark(&self, call: bool, name: &str, held: &str) -> Value {
        let first = if call { "Your call" } else { "Open" };
        let mut list = vec![("", first.to_string())];
        if call {
            list.push(("pick:review", "The review's fix".to_string()));
            list.push(("pick:session", format!("{name}'s fix")));
        }
        let each = |marks: &[(&'static str, &str)]| {
            let said = marks.iter();
            said.map(|(value, label)| (*value, label.to_string()))
                .collect::<Vec<_>>()
        };
        let (done, rest) = FINDING_MARKS.split_at(1);
        list.extend(each(done));
        if !held.is_empty() && FINDING_MARKS.iter().all(|(value, _)| *value != held) {
            list.push((held, capital(held)));
        }
        list.extend(each(rest));
        let shown = list
            .iter()
            .find(|(value, _)| *value == held)
            .unwrap_or(&list[0]);
        json!({"choices": choices(&list), "label": shown.1, "value": shown.0})
    }

    /// The fix and its fallback behind their fold, kept by `fix <head> <id>`; a call starts open.
    fn fix(&self, f: &Value, id: &str, call: bool) -> Value {
        let (fix, fallback) = (truthy(&f["fix"]), truthy(&f["fallback"]));
        if !fix && !fallback {
            return Value::Null;
        }
        let head = text(&self.pr["review"]["head"]);
        let part = format!("fix {head} {id}");
        let held = (self.kept)(&format!("{} {part}", self.key));
        let words = if truthy(&f["where"]) {
            "The suggested words"
        } else {
            "The fix"
        };
        json!({
            "words": words, "text": text(&f["fix"]), "fallback": text(&f["fallback"]), "stays": text(&f["stays"]),
            "key": format!("{} {head} {id}", self.key), "part": part,
            "open": held.map_or(call, |said| truthy(&said)),
        })
    }

    /// The changes a session was handed with this finding's fix.
    fn asked(&self, id: &str) -> Vec<Value> {
        let riders = MineItems::of(self.pr.0).riders(id);
        riders
            .into_iter()
            .map(|change| json!({"by": text(&change["by"]), "what": text(&change["what"])}))
            .collect()
    }

    /// A comment's row's id: its label, else its thread's id (`mineitems`).
    fn thread_of(&self, id: &str) -> Option<&Value> {
        let named = |thread: &&Value| match text(&thread["label"]) {
            "" => js_string(&thread["id"]) == id,
            label => label == id,
        };
        let threads = list(&self.pr["fromReviewers"]["threads"]);
        threads.iter().find(named)
    }

    fn comment(&self, id: &str) -> Value {
        self.thread_of(id)
            .map_or(Value::Null, |thread| self.one(thread))
    }

    /// Merge's line, only when Merge does not go: its kind and its words.
    fn merge(&self) -> Value {
        let merge = &self.pr["merge"];
        match truthy(&merge["text"]) {
            true => json!({"kind": text(&merge["kind"]), "text": text(&merge["text"])}),
            false => Value::Null,
        }
    }

    /// The row of a session's call: the reason it gave, from the ready point.
    fn session_call(&self) -> Value {
        let missing = &self.pr.0["ready"]["missing"];
        let words = list(missing)
            .iter()
            .find(|point| text(&point["kind"]) == SESSION_CALL)
            .map_or("", |point| text(&point["words"]));
        json!({"kind": SESSION_CALL, "text": words})
    }

    /// The call row: each open comment that is not a call.
    fn ended(&self) -> Value {
        let items = MineItems::of(self.pr.0).open();
        let open = items
            .iter()
            .filter(|item| item.kind == "comment" && !item.call);
        let parts: Vec<Value> = open
            .filter_map(|item| self.thread_of(&item.id))
            .map(|t| self.one(t))
            .collect();
        json!({"kind": "ended", "parts": parts})
    }

    /// A teammate's comment in full, its state, owner, replies, place, mark and the reply to post.
    fn one(&self, thread: &Value) -> Value {
        let id = js_string(&thread["id"]);
        let replies = Replies::of_comment(thread, &self.key, self.now);
        let value = text(&thread["mark"]);
        let marks: Vec<(&str, String)> = COMMENT_MARKS
            .iter()
            .map(|(v, l)| (*v, l.to_string()))
            .collect();
        let shown = COMMENT_MARKS
            .iter()
            .find(|(mark, _)| *mark == value)
            .unwrap_or(&COMMENT_MARKS[0]);
        json!({
            "kind": "comment", "id": id, "dom": self.dom("team", &id),
            "marked": truthy(&thread["mark"]) || truthy(&thread["answered"]),
            "first": replies.first(), "state": self.state(thread),
            "owner": OwnerLine::of(self.pr.0, self.now).json(text(&thread["label"])),
            "thread": replies.thread(1), "place": place_of(thread),
            "mark": {"choices": choices(&marks), "label": shown.1, "value": shown.0},
            "draft": self.draft(thread, &id),
        })
    }

    /// "outdated", "answered, waits for <login>", your session's word.
    fn state(&self, thread: &Value) -> Value {
        let answered = if truthy(&thread["resolved"]) {
            "resolved".to_string()
        } else if truthy(&thread["unread"]) {
            format!("waits for {} to read your reply", text(&thread["unread"]))
        } else if truthy(&thread["answered"]) && !truthy(&thread["noted"]) {
            format!("answered, waits for {}", waits_for(thread))
        } else {
            String::new()
        };
        json!({"outdated": truthy(&thread["outdated"]), "answered": answered,
            "said": truthy(&thread["said"]).then(|| self.said_words(&thread["said"]))})
    }

    /// Your session's word is fixed, and its push is not on GitHub yet.
    fn staged(&self, word: &Value) -> bool {
        let moved =
            truthy(&word["head"]) && truthy(&self.pr["head"]) && word["head"] != self.pr["head"];
        word["state"] == "fixed" && !truthy(&word["pushed"]) && !moved
    }

    /// Your session's word: "fixed, staged · <why>".
    fn said_words(&self, word: &Value) -> Value {
        let state = text(&word["state"]);
        let what = if state != "fixed" {
            state.to_string()
        } else if truthy(&word["pushed"]) {
            let short: String = text(&word["pushed"]).chars().take(7).collect();
            let replied = truthy(&word["posted"]) && !truthy(&word["unsure"]);
            format!(
                "fixed, pushed {short}{}",
                if replied { " · replied" } else { "" }
            )
        } else if self.staged(word) {
            "fixed, staged".to_string()
        } else {
            "fixed".to_string()
        };
        let why = match truthy(&word["why"]) {
            true => format!(" · {}", text(&word["why"])),
            false => String::new(),
        };
        let class = SAID
            .iter()
            .find(|(name, _)| *name == state)
            .map_or("unchanged", |(_, class)| class);
        json!({"look": class, "text": format!("{what}{why}")})
    }

    /// The reply your session drafted: Post once its fix is pushed, until a reply of yours is on GitHub or the thread
    /// is resolved.
    fn draft(&self, thread: &Value, id: &str) -> Value {
        let word = &thread["said"];
        if !truthy(&word["reply"]) || truthy(&thread["replied"]) || truthy(&thread["resolved"]) {
            return Value::Null;
        }
        let (head, post) = if truthy(&word["posted"]) {
            (
                format!("your reply, posted {}", said(&word["posted"], self.now)),
                Value::Null,
            )
        } else if self.staged(word) {
            (
                "reply to post once the fix is pushed".to_string(),
                Value::Null,
            )
        } else {
            let place = if truthy(&thread["kind"]) {
                "in the PR's conversation"
            } else {
                "in this comment's thread"
            };
            let title = format!("Posts this reply on GitHub in your name, {place}");
            (
                "reply to post".to_string(),
                json!({"thread": id, "title": title}),
            )
        };
        json!({"head": head, "text": text(&word["reply"]), "post": post})
    }
}

/// "fixed locally" as "Fixed locally".
fn capital(words: &str) -> String {
    let mut chars = words.chars();
    let first = chars.next().map(|c| c.to_uppercase().collect::<String>());
    format!("{}{}", first.unwrap_or_default(), chars.as_str())
}

/// The login you answered: the last comment that is not yours, else the thread's author.
fn waits_for(thread: &Value) -> &str {
    let theirs = list(&thread["comments"])
        .iter()
        .rev()
        .find(|c| !truthy(&c["mine"]));
    text(theirs.map_or(&thread["by"], |c| &c["by"]))
}

/// Where a comment is: "src/a.rs:42", "in the conversation", "in a review"; its link is the thread on GitHub.
fn place_of(thread: &Value) -> Value {
    let kind = text(&thread["kind"]);
    let said = match ON_NO_LINE.iter().find(|(name, _)| *name == kind) {
        Some((_, said)) => said.to_string(),
        None => {
            let path = if truthy(&thread["path"]) {
                text(&thread["path"])
            } else {
                "the PR"
            };
            match truthy(&thread["line"]) {
                true => format!("{path}:{}", js_string(&thread["line"])),
                false => path.to_string(),
            }
        }
    };
    let title = if truthy(&thread["kind"]) {
        "This comment on GitHub"
    } else {
        "This thread on GitHub"
    };
    json!({"url": text(&thread["url"]), "title": title, "text": said})
}
