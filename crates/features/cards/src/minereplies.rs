use crate::cardthread::{ThreadAnswer, ThreadAnswerPart, ThreadWaiting};
use prw_answers::foldopens::{ReplyLine, ReplyPart, ReplyThread, ReplyWait};
use prw_answers::myprs::Piece;

use crate::mineentry::said_str;
use crate::owncard::OwnCard;
use crate::team::{ReviewerThread, ThreadComment};

const SHOWN: usize = 3;

enum Source<'a> {
    Answers(&'a [ThreadAnswer]),
    Comments(&'a [ThreadComment]),
}

pub(crate) struct Replies<'a> {
    source: Source<'a>,
    wait: Option<&'a ThreadWaiting>,
    place: String,
    now: i64,
}

impl<'a> Replies<'a> {
    pub(crate) fn of_finding(pr: &'a OwnCard, key: &str, id: &str, now: i64) -> Replies<'a> {
        let (lines, wait) = match &pr.thread {
            Some(shown) => (
                shown.threads.get(id).map_or(&[][..], Vec::as_slice),
                shown.waiting.get(id),
            ),
            None => (&[][..], None),
        };
        Replies {
            source: Source::Answers(lines),
            wait,
            place: format!("{key} {id}"),
            now,
        }
    }

    pub(crate) fn of_comment(thread: &'a ReviewerThread, key: &str, now: i64) -> Replies<'a> {
        Replies {
            source: Source::Comments(&thread.comments),
            wait: None,
            place: format!("{key} {}", thread.id),
            now,
        }
    }

    fn answer_line(&self, said_line: &ThreadAnswer, n: usize) -> ReplyLine {
        let key = format!("{} {n}", self.place);
        let parts = said_line
            .parts
            .iter()
            .enumerate()
            .map(|(p, part)| part_of(part, &format!("{key} {p}")))
            .collect();
        ReplyLine {
            who: said_line.who.clone(),
            at: said_str(said_line.at.as_deref(), self.now),
            key,
            parts,
        }
    }

    fn comment_line(&self, comment: &ThreadComment, n: usize) -> ReplyLine {
        let key = format!("{} {n}", self.place);
        ReplyLine {
            who: comment.by.clone(),
            at: said_str(
                (!comment.at.is_empty()).then_some(comment.at.as_str()),
                self.now,
            ),
            key,
            parts: vec![ReplyPart::Text {
                pieces: Piece::parse(&comment.text),
            }],
        }
    }

    pub(crate) fn thread(&self, from: usize) -> Option<ReplyThread> {
        let mut lines: Vec<ReplyLine> = match self.source {
            Source::Answers(list) => list
                .iter()
                .enumerate()
                .skip(from)
                .map(|(n, one)| self.answer_line(one, n))
                .collect(),
            Source::Comments(list) => list
                .iter()
                .enumerate()
                .skip(from)
                .map(|(n, one)| self.comment_line(one, n))
                .collect(),
        };
        if lines.is_empty() && self.wait.is_none() {
            return None;
        }
        let cut = lines.len().saturating_sub(SHOWN);
        let newest = lines.split_off(cut);
        let older = lines;
        let earlier = match older.len() {
            0 => String::new(),
            1 => "1 earlier reply".to_string(),
            many => format!("{many} earlier replies"),
        };
        let waits = self.wait.map(|wait| ReplyWait {
            since: said_str(
                (!wait.since.is_empty()).then_some(wait.since.as_str()),
                self.now,
            ),
            why: wait.why.clone(),
        });
        Some(ReplyThread {
            older,
            earlier,
            newest,
            wait: waits,
        })
    }

    pub(crate) fn first(&self) -> Option<ReplyLine> {
        match self.source {
            Source::Answers(list) => list.first().map(|one| self.answer_line(one, 0)),
            Source::Comments(list) => list.first().map(|one| self.comment_line(one, 0)),
        }
    }
}

fn part_of(part: &ThreadAnswerPart, key: &str) -> ReplyPart {
    match part {
        ThreadAnswerPart::Text { text } => ReplyPart::Text {
            pieces: Piece::parse(text),
        },
        ThreadAnswerPart::List { start, items } => ReplyPart::List {
            start: *start,
            items: items.iter().map(|item| Piece::parse(item)).collect(),
        },
        ThreadAnswerPart::Code { text } => ReplyPart::Code { text: text.clone() },
        ThreadAnswerPart::Diff { line, text } => ReplyPart::Diff {
            line: line.clone(),
            text: text.clone(),
            key: key.to_string(),
        },
    }
}
