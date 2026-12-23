use prw_answers::foldopens::{
    CommentDraft, CommentOpens, CommentSaid, CommentState, DraftPost, EndedPart, EndedSession,
    FindingOpens, FindingSettle, FindingSettleBy, FoldFix, FoldMark, FoldOpens, FoldPlace,
    FoldReplies, MarkChoice, MergeLine, SettledFindingOpens,
};
use prw_types::capital::capital;
use serde_json::Value;

use crate::minebehind::BehindBody;
use crate::minecheck::CheckBody;
use crate::mineentry::{list, said, text, truthy, unmarked, Entry};
use crate::minefold::SESSION_CALL;
use crate::minehanded::HandedBody;
use crate::mineitems::js_string;
use crate::mineownerline::OwnerLine;
use crate::minereplies::Replies;
use crate::minewait::WaitBody;
use crate::pageheader::PageHeader;

const FINDING_MARKS: [(&str, &str); 3] = [
    ("done", "Done"),
    ("not relevant", "Not relevant"),
    ("left as is", "Left as is"),
];
const COMMENT_MARKS: [(&str, &str); 4] = [
    ("", "Mark"),
    ("done", "Done"),
    ("not relevant", "Not relevant"),
    ("left as is", "Left as is"),
];
const ON_NO_LINE: [(&str, &str); 2] = [
    ("conversation", "in the conversation"),
    ("review", "in a review"),
];
const SAID: [(&str, &str); 3] = [
    ("fixed", "fixed"),
    ("your call", "call"),
    ("not changed", "unchanged"),
];
const FIXED: [&str; 3] = ["fixed", "done", "fixed locally"];

struct Opens<'a> {
    pr: Entry<'a>,
    key: String,
    now: i64,
}

pub(crate) fn row_body(
    pr: &Value,
    header: &PageHeader,
    now: i64,
    kind: &str,
    id: &str,
) -> Option<FoldOpens> {
    let opens = Opens::of(pr, now);
    match kind {
        "finding" => opens.finding(id),
        "comment" => opens.comment(id),
        "ended" => opens.ended(),
        SESSION_CALL => Some(opens.session_call()),
        "check" => CheckBody::of(opens.pr.0, &opens.key, now)
            .build(id)
            .map(Box::new)
            .map(FoldOpens::Check),
        "change" => HandedBody::build(opens.pr.0, id, now)
            .map(Box::new)
            .map(FoldOpens::Change),
        kind @ ("conflict" | "behind") => BehindBody::of(opens.pr.0, header, now).build(kind),
        "wait" | "go" | "afterClosed" => Some(FoldOpens::Wait(Box::new(WaitBody::build(
            opens.pr.0, &opens.key, now,
        )))),
        "merge" => Some(FoldOpens::Merge {
            line: opens.merge(),
        }),
        _ => None,
    }
}

pub(crate) fn settled_body(pr: &Value, now: i64, kind: &str, id: &str) -> Option<FoldOpens> {
    let opens = Opens::of(pr, now);
    match kind {
        "finding" => opens.settled_finding(id),
        "comment" => opens.comment(id),
        "change" => HandedBody::build(pr, id, now)
            .map(Box::new)
            .map(FoldOpens::Change),
        _ => None,
    }
}

impl<'a> Opens<'a> {
    fn of(pr: &'a Value, now: i64) -> Opens<'a> {
        Opens {
            pr: Entry(pr),
            key: format!("{}#{}", text(&pr["repo"]), js_string(&pr["number"])),
            now,
        }
    }

    fn finding(&self, id: &str) -> Option<FoldOpens> {
        let f = list(&self.pr["review"]["findings"])
            .iter()
            .find(|f| js_string(&f["id"]) == id)?;
        let settle = &self.pr["settle"]["findings"][id];
        let call = settle["kind"] == "call";
        let tell = &self.pr["thread"]["tell"];
        let name = match text(&tell["name"]) {
            "" => "your session",
            named => named,
        };
        let told = truthy(&self.pr["thread"]["told"][id]);
        let settled = truthy(settle).then(|| FindingSettle {
            kind: text(&settle["kind"]).to_string(),
            text: text(&settle["text"]).to_string(),
            call,
            by: FindingSettleBy {
                id: text(&tell["session"]).to_string(),
                name: name.to_string(),
                link: truthy(&tell["name"]) && truthy(&tell["session"]),
            },
            review: text(&settle["review"]).to_string(),
            session: text(&settle["session"]).to_string(),
        });
        let why = if truthy(settle) {
            String::new()
        } else {
            text(&f["why"]).to_string()
        };
        Some(FoldOpens::Finding(Box::new(FindingOpens {
            id: id.to_string(),
            problem: text(&f["problem"]).to_string(),
            settle: settled,
            why,
            owner: OwnerLine::of(self.pr.0, self.now).build(id),
            thread: Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
            place: self.finding_place(f),
            send: !truthy(&self.pr["ticketClaim"]) && !call && unmarked(f) && !told,
            mark: Some(Self::finding_mark(call, name, "")),
            fix: self.fix(f, id),
        })))
    }

    fn settled_finding(&self, id: &str) -> Option<FoldOpens> {
        let f = list(&self.pr["review"]["findings"])
            .iter()
            .find(|f| js_string(&f["id"]) == id)?;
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
        let replies = (count > 0).then(|| {
            let word = if count == 1 { "reply" } else { "replies" };
            FoldReplies {
                summary: format!("{count} {word}"),
                key: format!("{} {id}", self.key),
                part: format!("replies {id}"),
                thread: Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
            }
        });
        Some(FoldOpens::SettledFinding(Box::new(SettledFindingOpens {
            id: id.to_string(),
            problem: text(&f["problem"]).to_string(),
            how,
            fixed: FIXED.contains(&mark),
            place: self.finding_place(f),
            replies,
            mark: Some(Self::finding_mark(settle["kind"] == "call", name, mark)),
        })))
    }

    fn finding_place(&self, f: &Value) -> FoldPlace {
        let url = &self.pr["url"];
        if truthy(&f["where"]) || !truthy(&f["file"]) {
            let said = if truthy(&f["where"]) {
                text(&f["where"])
            } else {
                "the PR"
            };
            return FoldPlace {
                url: text(url).to_string(),
                title: "The PR on GitHub".to_string(),
                text: said.to_string(),
            };
        }
        let (file, line) = (text(&f["file"]), js_string(&f["line"]));
        let at = if truthy(&f["line"]) {
            format!(":{line}")
        } else {
            String::new()
        };
        let link = if truthy(&f["link"]) { &f["link"] } else { url };
        let title = if truthy(&f["line"]) {
            format!("{file}, line {line}, on GitHub at the head reviewed")
        } else {
            file.to_string()
        };
        FoldPlace {
            url: text(link).to_string(),
            title,
            text: format!("{file}{at}"),
        }
    }

    fn finding_mark(call: bool, name: &str, held: &str) -> FoldMark {
        let first = if call { "Your call" } else { "Open" };
        let mut choices = vec![MarkChoice {
            value: String::new(),
            label: first.to_string(),
        }];
        if call {
            choices.push(MarkChoice {
                value: "pick:review".to_string(),
                label: "The review's fix".to_string(),
            });
            choices.push(MarkChoice {
                value: "pick:session".to_string(),
                label: format!("{name}'s fix"),
            });
        }
        let push_all = |out: &mut Vec<MarkChoice>, marks: &[(&str, &str)]| {
            out.extend(marks.iter().map(|(value, label)| MarkChoice {
                value: (*value).to_string(),
                label: (*label).to_string(),
            }));
        };
        let (done, rest) = FINDING_MARKS.split_at(1);
        push_all(&mut choices, done);
        if !held.is_empty() && FINDING_MARKS.iter().all(|(value, _)| *value != held) {
            choices.push(MarkChoice {
                value: held.to_string(),
                label: capital(held),
            });
        }
        push_all(&mut choices, rest);
        let shown = choices
            .iter()
            .find(|choice| choice.value == held)
            .unwrap_or(&choices[0]);
        let (label, value) = (shown.label.clone(), shown.value.clone());
        FoldMark {
            choices,
            label,
            value,
        }
    }

    fn fix(&self, f: &Value, id: &str) -> Option<FoldFix> {
        let (fix, fallback) = (truthy(&f["fix"]), truthy(&f["fallback"]));
        if !fix && !fallback {
            return None;
        }
        let head = text(&self.pr["review"]["head"]);
        let words = if truthy(&f["where"]) {
            "The suggested words"
        } else {
            "The fix"
        };
        Some(FoldFix {
            words: words.to_string(),
            text: text(&f["fix"]).to_string(),
            fallback: text(&f["fallback"]).to_string(),
            stays: text(&f["stays"]).to_string(),
            key: format!("{} {head} {id}", self.key),
            part: format!("fix {head} {id}"),
        })
    }

    fn thread_of(&self, id: &str) -> Option<&Value> {
        let named = |thread: &&Value| match text(&thread["label"]) {
            "" => js_string(&thread["id"]) == id,
            label => label == id,
        };
        let threads = list(&self.pr["fromReviewers"]["threads"]);
        threads.iter().find(named)
    }

    fn comment(&self, id: &str) -> Option<FoldOpens> {
        self.thread_of(id)
            .map(|thread| FoldOpens::Comment(Box::new(self.one(thread))))
    }

    fn merge(&self) -> Option<MergeLine> {
        let merge = &self.pr["merge"];
        truthy(&merge["text"]).then(|| MergeLine {
            kind: text(&merge["kind"]).to_string(),
            text: text(&merge["text"]).to_string(),
        })
    }

    fn session_call(&self) -> FoldOpens {
        let missing = &self.pr.0["ready"]["missing"];
        let words = list(missing)
            .iter()
            .find(|point| text(&point["kind"]) == SESSION_CALL)
            .map_or("", |point| text(&point["words"]));
        FoldOpens::SessionCall {
            text: words.to_string(),
        }
    }

    fn ended(&self) -> Option<FoldOpens> {
        let mut parts: Vec<EndedPart> = list(&self.pr["endedFix"])
            .iter()
            .filter(|session| !text(&session["id"]).is_empty())
            .map(|session| {
                let id = text(&session["id"]);
                EndedPart::Session(EndedSession {
                    id: id.to_string(),
                    name: id.to_string(),
                    ended_at: said(&session["endedAt"], self.now),
                })
            })
            .collect();
        parts.extend(
            self.pr
                .open_comments()
                .into_iter()
                .map(|t| EndedPart::Comment(Box::new(self.one(t)))),
        );
        (!parts.is_empty()).then_some(FoldOpens::Ended { parts })
    }

    fn one(&self, thread: &Value) -> CommentOpens {
        let id = js_string(&thread["id"]);
        let replies = Replies::of_comment(thread, &self.key, self.now);
        let value = text(&thread["mark"]);
        let choices: Vec<MarkChoice> = COMMENT_MARKS
            .iter()
            .map(|(v, l)| MarkChoice {
                value: (*v).to_string(),
                label: (*l).to_string(),
            })
            .collect();
        let shown = COMMENT_MARKS
            .iter()
            .find(|(mark, _)| *mark == value)
            .unwrap_or(&COMMENT_MARKS[0]);
        CommentOpens {
            id: id.clone(),
            first: replies.first(),
            state: Self::state(thread),
            owner: OwnerLine::of(self.pr.0, self.now).build(text(&thread["label"])),
            thread: replies.thread(1),
            place: place_of(thread),
            mark: Some(FoldMark {
                choices,
                label: shown.1.to_string(),
                value: shown.0.to_string(),
            }),
            draft: self.draft(thread, &id),
        }
    }

    fn state(thread: &Value) -> CommentState {
        let answered = if truthy(&thread["resolved"]) {
            "resolved".to_string()
        } else if truthy(&thread["unread"]) {
            format!("waits for {} to read your reply", text(&thread["unread"]))
        } else if truthy(&thread["answered"]) && !truthy(&thread["noted"]) {
            format!("answered, waits for {}", waits_for(thread))
        } else {
            String::new()
        };
        CommentState {
            outdated: truthy(&thread["outdated"]),
            answered,
            said: truthy(&thread["said"]).then(|| Self::said_words(&thread["said"])),
        }
    }

    fn staged(word: &Value) -> bool {
        word["state"] == "fixed" && !truthy(&word["pushed"])
    }

    fn said_words(word: &Value) -> CommentSaid {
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
        } else {
            "fixed, staged".to_string()
        };
        let why = if truthy(&word["why"]) {
            format!(" · {}", text(&word["why"]))
        } else {
            String::new()
        };
        let class = SAID
            .iter()
            .find(|(name, _)| *name == state)
            .map_or("unchanged", |(_, class)| class);
        CommentSaid {
            look: class.to_string(),
            text: format!("{what}{why}"),
        }
    }

    fn draft(&self, thread: &Value, id: &str) -> Option<CommentDraft> {
        let word = &thread["said"];
        if !truthy(&word["reply"]) || truthy(&thread["resolved"]) {
            return None;
        }
        let (head, post) = if truthy(&word["posted"]) {
            (
                format!("your reply, posted {}", said(&word["posted"], self.now)),
                None,
            )
        } else if Self::staged(word) {
            ("reply to post once the fix is pushed".to_string(), None)
        } else {
            let place = if truthy(&thread["kind"]) {
                "in the PR's conversation"
            } else {
                "in this comment's thread"
            };
            let title = format!("Posts this reply on GitHub in your name, {place}");
            (
                "reply to post".to_string(),
                Some(DraftPost {
                    thread: id.to_string(),
                    title,
                }),
            )
        };
        Some(CommentDraft {
            head,
            text: text(&word["reply"]).to_string(),
            post,
        })
    }
}

fn waits_for(thread: &Value) -> &str {
    let theirs = list(&thread["comments"])
        .iter()
        .rev()
        .find(|c| !truthy(&c["mine"]));
    text(theirs.map_or(&thread["by"], |c| &c["by"]))
}

fn place_of(thread: &Value) -> FoldPlace {
    let kind = text(&thread["kind"]);
    let said = if let Some((_, said)) = ON_NO_LINE.iter().find(|(name, _)| *name == kind) {
        said.to_string()
    } else {
        let path = if truthy(&thread["path"]) {
            text(&thread["path"])
        } else {
            "the PR"
        };
        if truthy(&thread["line"]) {
            format!("{path}:{}", js_string(&thread["line"]))
        } else {
            path.to_string()
        }
    };
    let title = if truthy(&thread["kind"]) {
        "This comment on GitHub"
    } else {
        "This thread on GitHub"
    };
    FoldPlace {
        url: text(&thread["url"]).to_string(),
        title: title.to_string(),
        text: said,
    }
}

#[cfg(test)]
#[path = "tests/mineopens.rs"]
mod tests;
