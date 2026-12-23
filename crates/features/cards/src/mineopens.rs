use prw_answers::foldopens::{
    CommentDraft, CommentOpens, CommentSaid, CommentState, DraftPost, EndedPart, EndedSession,
    FindingOpens, FindingSettle, FindingSettleBy, FoldFix, FoldMark, FoldOpens, FoldPlace,
    FoldReplies, MarkChoice, MergeLine, SettledFindingOpens,
};
use prw_types::capital::capital;

use crate::card::ThreadSaid;
use crate::items::{ListedFinding, SettleKind};
use crate::minebehind::BehindBody;
use crate::minecheck::CheckBody;
use crate::mineentry::{said_str, unmarked, Entry};
use crate::minefold::SESSION_CALL;
use crate::minehanded::HandedBody;
use crate::mineownerline::OwnerLine;
use crate::minereplies::Replies;
use crate::minewait::WaitBody;
use crate::owncard::OwnCard;
use crate::pageheader::PageHeader;
use crate::ready::ReadyKind;
use crate::team::ReviewerThread;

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
    pr: &OwnCard,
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

pub(crate) fn settled_body(pr: &OwnCard, now: i64, kind: &str, id: &str) -> Option<FoldOpens> {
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
    fn of(pr: &'a OwnCard, now: i64) -> Opens<'a> {
        Opens {
            pr: Entry(pr),
            key: pr.key(),
            now,
        }
    }

    fn finding(&self, id: &str) -> Option<FoldOpens> {
        let f = self
            .pr
            .review
            .as_ref()?
            .findings
            .iter()
            .find(|f| f.id == id)?;
        let settle = self.pr.settle.findings.get(id);
        let call = settle.is_some_and(|s| s.kind == SettleKind::Call);
        let tell = self.pr.thread.as_ref().and_then(|t| t.tell.as_ref());
        let tell_name = tell.and_then(|t| t.name.as_deref()).unwrap_or("");
        let tell_session = tell.and_then(|t| t.session.as_deref()).unwrap_or("");
        let name = if tell_name.is_empty() {
            "your session"
        } else {
            tell_name
        };
        let told = self
            .pr
            .thread
            .as_ref()
            .and_then(|t| t.told.get(id))
            .is_some_and(|at| !at.is_empty());
        let settled = settle.map(|settle| FindingSettle {
            kind: settle.kind.as_str().to_string(),
            text: settle.text.clone(),
            call,
            by: FindingSettleBy {
                id: tell_session.to_string(),
                name: name.to_string(),
                link: !tell_name.is_empty() && !tell_session.is_empty(),
            },
            review: settle.review.clone(),
            session: settle.session.clone(),
        });
        let why = if settle.is_some() {
            String::new()
        } else {
            f.why.clone()
        };
        Some(FoldOpens::Finding(Box::new(FindingOpens {
            id: id.to_string(),
            problem: f.problem.clone().unwrap_or_default(),
            settle: settled,
            why,
            owner: OwnerLine::of(self.pr.0, self.now).build(id),
            thread: Replies::of_finding(self.pr.0, &self.key, id, self.now).thread(0),
            place: self.finding_place(f),
            send: self.pr.ticket_claim.is_none() && !call && unmarked(f) && !told,
            mark: Some(Self::finding_mark(call, name, "")),
            fix: self.fix(f, id),
        })))
    }

    fn settled_finding(&self, id: &str) -> Option<FoldOpens> {
        let f = self
            .pr
            .review
            .as_ref()?
            .findings
            .iter()
            .find(|f| f.id == id)?;
        let settle = self.pr.settle.findings.get(id);
        let mark = f.mark.as_str();
        let said = settle
            .map(|s| s.text.as_str())
            .into_iter()
            .chain(std::iter::once(f.why.as_str()))
            .find(|words| !words.is_empty());
        let how = said.map_or_else(|| format!("Marked {mark}"), str::to_string);
        let name = self
            .pr
            .thread
            .as_ref()
            .and_then(|t| t.tell.as_ref())
            .and_then(|t| t.name.as_deref())
            .filter(|n| !n.is_empty())
            .unwrap_or("your session");
        let count = self
            .pr
            .thread
            .as_ref()
            .and_then(|t| t.threads.get(id))
            .map_or(0, Vec::len);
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
            problem: f.problem.clone().unwrap_or_default(),
            how,
            fixed: FIXED.contains(&mark),
            place: self.finding_place(f),
            replies,
            mark: Some(Self::finding_mark(
                settle.is_some_and(|s| s.kind == SettleKind::Call),
                name,
                mark,
            )),
        })))
    }

    fn finding_place(&self, f: &ListedFinding) -> FoldPlace {
        let url = self.pr.url.as_str();
        let area = f.area.as_deref().unwrap_or("");
        let file = f.file.as_deref().unwrap_or("");
        if !area.is_empty() || file.is_empty() {
            let said = if area.is_empty() { "the PR" } else { area };
            return FoldPlace {
                url: url.to_string(),
                title: "The PR on GitHub".to_string(),
                text: said.to_string(),
            };
        }
        let line = f.line.filter(|n| *n > 0);
        let at = line.map_or_else(String::new, |n| format!(":{n}"));
        let link = f.link.as_deref().filter(|l| !l.is_empty()).unwrap_or(url);
        let title = match line {
            Some(n) => format!("{file}, line {n}, on GitHub at the head reviewed"),
            None => file.to_string(),
        };
        FoldPlace {
            url: link.to_string(),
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

    fn fix(&self, f: &ListedFinding, id: &str) -> Option<FoldFix> {
        let fix = f.fix.as_deref().unwrap_or("");
        let fallback = f.fallback.as_deref().unwrap_or("");
        if fix.is_empty() && fallback.is_empty() {
            return None;
        }
        let head = self
            .pr
            .review
            .as_ref()
            .and_then(|r| r.head.as_deref())
            .unwrap_or("");
        let words = if f.area.as_deref().is_some_and(|w| !w.is_empty()) {
            "The suggested words"
        } else {
            "The fix"
        };
        Some(FoldFix {
            words: words.to_string(),
            text: fix.to_string(),
            fallback: fallback.to_string(),
            stays: f.stays.clone().unwrap_or_default(),
            key: format!("{} {head} {id}", self.key),
            part: format!("fix {head} {id}"),
        })
    }

    fn thread_of(&self, id: &str) -> Option<&ReviewerThread> {
        self.pr.from_reviewers.threads.iter().find(|thread| {
            match thread.label.as_deref().filter(|l| !l.is_empty()) {
                Some(label) => label == id,
                None => thread.id == id,
            }
        })
    }

    fn comment(&self, id: &str) -> Option<FoldOpens> {
        self.thread_of(id)
            .map(|thread| FoldOpens::Comment(Box::new(self.one(thread))))
    }

    fn merge(&self) -> Option<MergeLine> {
        let merge = self.pr.merge.as_ref()?;
        (!merge.text.is_empty()).then(|| MergeLine {
            kind: merge.kind.as_str().into(),
            text: merge.text.clone(),
        })
    }

    fn session_call(&self) -> FoldOpens {
        let words = self
            .pr
            .ready
            .as_ref()
            .and_then(|ready| {
                ready
                    .missing
                    .iter()
                    .find(|point| point.kind == ReadyKind::SessionCall)
            })
            .and_then(|point| point.words.as_deref())
            .unwrap_or("");
        FoldOpens::SessionCall {
            text: words.to_string(),
        }
    }

    fn ended(&self) -> Option<FoldOpens> {
        let mut parts: Vec<EndedPart> = self
            .pr
            .ended_fix
            .iter()
            .filter(|session| !session.id.is_empty())
            .map(|session| {
                EndedPart::Session(EndedSession {
                    id: session.id.clone(),
                    name: session.id.clone(),
                    ended_at: said_str(session.ended_at.as_deref(), self.now),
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

    fn one(&self, thread: &ReviewerThread) -> CommentOpens {
        let replies = Replies::of_comment(thread, &self.key, self.now);
        let value = thread.mark.as_str();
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
            id: thread.id.clone(),
            first: replies.first(),
            state: Self::state(thread),
            owner: OwnerLine::of(self.pr.0, self.now).build(thread.label.as_deref().unwrap_or("")),
            thread: replies.thread(1),
            place: place_of(thread),
            mark: Some(FoldMark {
                choices,
                label: shown.1.to_string(),
                value: shown.0.to_string(),
            }),
            draft: self.draft(thread),
        }
    }

    fn state(thread: &ReviewerThread) -> CommentState {
        let answered = if thread.lifecycle.resolved {
            "resolved".to_string()
        } else if let Some(unread) = thread.unread.as_deref().filter(|u| !u.is_empty()) {
            format!("waits for {unread} to read your reply")
        } else if thread.answered && !thread.lifecycle.noted {
            format!("answered, waits for {}", waits_for(thread))
        } else {
            String::new()
        };
        CommentState {
            outdated: thread.outdated,
            answered,
            said: thread.said.as_ref().map(Self::said_words),
        }
    }

    fn staged(word: &ThreadSaid) -> bool {
        word.state == "fixed" && word.pushed.as_deref().is_none_or(str::is_empty)
    }

    fn said_words(word: &ThreadSaid) -> CommentSaid {
        let state = word.state.as_str();
        let what = if state != "fixed" {
            state.to_string()
        } else if let Some(pushed) = word.pushed.as_deref().filter(|p| !p.is_empty()) {
            let short: String = pushed.chars().take(7).collect();
            let replied = word.posted.as_deref().is_some_and(|p| !p.is_empty()) && !word.unsure;
            format!(
                "fixed, pushed {short}{}",
                if replied { " · replied" } else { "" }
            )
        } else {
            "fixed, staged".to_string()
        };
        let why = if word.why.is_empty() {
            String::new()
        } else {
            format!(" · {}", word.why)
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

    fn draft(&self, thread: &ReviewerThread) -> Option<CommentDraft> {
        let word = thread.said.as_ref()?;
        if word.reply.is_empty() || thread.lifecycle.resolved {
            return None;
        }
        let (head, post) = if let Some(posted) = word.posted.as_deref().filter(|p| !p.is_empty()) {
            (
                format!("your reply, posted {}", said_str(Some(posted), self.now)),
                None,
            )
        } else if Self::staged(word) {
            ("reply to post once the fix is pushed".to_string(), None)
        } else {
            let place = if thread.kind.is_empty() {
                "in this comment's thread"
            } else {
                "in the PR's conversation"
            };
            let title = format!("Posts this reply on GitHub in your name, {place}");
            (
                "reply to post".to_string(),
                Some(DraftPost {
                    thread: thread.id.clone(),
                    title,
                }),
            )
        };
        Some(CommentDraft {
            head,
            text: word.reply.clone(),
            post,
        })
    }
}

fn waits_for(thread: &ReviewerThread) -> &str {
    let theirs = thread.comments.iter().rev().find(|c| !c.mine);
    theirs.map_or(thread.by.as_str(), |c| c.by.as_str())
}

fn place_of(thread: &ReviewerThread) -> FoldPlace {
    let said = if let Some((_, said)) = ON_NO_LINE.iter().find(|(name, _)| *name == thread.kind) {
        said.to_string()
    } else {
        let path = if thread.path.is_empty() {
            "the PR"
        } else {
            thread.path.as_str()
        };
        if thread.line > 0 {
            format!("{path}:{}", thread.line)
        } else {
            path.to_string()
        }
    };
    let title = if thread.kind.is_empty() {
        "This thread on GitHub"
    } else {
        "This comment on GitHub"
    };
    FoldPlace {
        url: thread.url.clone(),
        title: title.to_string(),
        text: said,
    }
}

#[cfg(test)]
#[path = "tests/mineopens.rs"]
mod tests;
