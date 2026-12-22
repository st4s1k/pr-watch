use crate::expand::{Comment, Comments};
use crate::ticketparts::ShownPart;
use std::sync::mpsc::Receiver;

const WRITERS_NAMED: usize = 2;

pub enum TicketComments {
    Reading(Receiver<Result<Comments, String>>),
    Failed(String),
    Read(CommentThreads),
}

impl TicketComments {
    pub fn of(key: &str, answer: Result<Comments, String>) -> Self {
        match answer {
            Err(why) => Self::Failed(format!("Can't read Jira comments: {why}")),
            Ok(all) => match all.failure() {
                Some(why) => Self::Failed(why.to_string()),
                None => Self::Read(CommentThreads::of(key, &all)),
            },
        }
    }
}

pub struct CommentThreads {
    pub count: usize,
    pub writers: String,
    pub threads: Vec<CommentThread>,
}

impl CommentThreads {
    fn of(key: &str, all: &Comments) -> Self {
        let threads: Vec<CommentThread> = all
            .threads_of(key)
            .into_iter()
            .map(|(first, replies)| CommentThread {
                first: ShownComment::of(first),
                replies: replies.into_iter().map(ShownComment::of).collect(),
            })
            .collect();
        Self {
            count: all.count_of(key),
            writers: Self::first_writers(&threads),
            threads,
        }
    }

    fn first_writers(threads: &[CommentThread]) -> String {
        let names = threads
            .iter()
            .flat_map(|thread| std::iter::once(&thread.first).chain(&thread.replies))
            .map(|one| one.who.as_str())
            .filter(|who| !who.is_empty());
        let mut writers: Vec<&str> = Vec::new();
        for who in names {
            if !writers.contains(&who) {
                writers.push(who);
            }
        }
        writers.truncate(WRITERS_NAMED);
        writers.join(", ")
    }
}

pub struct CommentThread {
    pub first: ShownComment,
    pub replies: Vec<ShownComment>,
}

pub struct ShownComment {
    pub who: String,
    pub when: String,
    pub url: String,
    pub parts: Vec<ShownPart>,
}

impl ShownComment {
    fn of(one: &Comment) -> Self {
        Self {
            who: one.who.clone(),
            when: one.when(),
            url: one.url.clone(),
            parts: ShownPart::of_comment(one),
        }
    }
}
