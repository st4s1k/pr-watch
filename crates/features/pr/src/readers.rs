use prw_core::log::OrLog;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::clock;
use prw_types::failure::Failure;

use crate::picture::{Picture, Thread};

pub struct Readers<'a> {
    conn: &'a Db,
    pic: &'a Picture,
}

impl Readers<'_> {
    pub const WAITS: &'static str = "waits";

    pub fn settle(pic: &mut Picture, conn: &Db) {
        let found: Vec<String> = {
            let readers = Readers { conn, pic };
            pic.threads
                .iter()
                .map(|thread| readers.of(thread))
                .collect()
        };
        for (thread, login) in pic.threads.iter_mut().zip(found) {
            thread.unread = login;
        }
    }

    pub fn keep(conn: &Db, key: &str, thread: &str, reply: i64) -> Result<(), Failure> {
        keep::Keep::on(conn).note_put(Self::WAITS, &format!("{key}/{thread}"), &reply.to_string())
    }

    pub fn release(conn: &Db, key: &str, thread: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(Self::WAITS, &format!("{key}/{thread}"))
    }

    pub fn forget_gone(pic: &Picture, conn: &Db) {
        let under = format!("{}/", pic.key);
        let Ok(notes) = keep::Keep::on(conn).notes_under(Self::WAITS, &under) else {
            return;
        };
        for (name, _) in notes {
            let id = name.strip_prefix(&under).unwrap_or_default();
            if !id.is_empty() && !pic.threads.iter().any(|thread| thread.id == id) {
                Self::release(conn, &pic.key, id).or_log("a hold on a reply is not forgotten");
            }
        }
    }

    fn of(&self, thread: &Thread) -> String {
        if thread.flags.approved || !thread.marked.is_empty() {
            return String::new();
        }
        let (Some(since), Some(reader)) = (self.replied_at(thread), Self::reader(thread)) else {
            return String::new();
        };
        if self.spoke_since(reader, since) || self.approved_since(reader, since) {
            return String::new();
        }
        reader.to_string()
    }

    fn replied_at(&self, thread: &Thread) -> Option<i64> {
        let key = &self.pic.key;
        let waiting: i64 = keep::Keep::on(self.conn)
            .note_get(Self::WAITS, &format!("{key}/{}", thread.id))
            .ok()??
            .parse()
            .ok()?;
        let last = keep::Replies::on(self.conn).last(key, &thread.id).ok()??;
        (last.reply.id == waiting && last.state == keep::Say::Posted).then(|| {
            thread
                .comments
                .iter()
                .filter(|say| say.mine)
                .filter_map(|say| clock::parse(&say.at))
                .fold(last.since, i64::max)
        })
    }

    fn reader(thread: &Thread) -> Option<&str> {
        let latest = thread.comments.iter().rev().find(|say| !say.mine);
        let (login, opener) = match latest {
            Some(say) => (say.by.as_str(), false),
            None => (thread.by.as_str(), true),
        };
        let bot = login.to_ascii_lowercase().ends_with("[bot]")
            || (thread.bot && (opener || login.eq_ignore_ascii_case(&thread.by)));
        let gone = login.is_empty() || login.eq_ignore_ascii_case("ghost");
        (!bot && !gone).then_some(login)
    }

    fn spoke_since(&self, reader: &str, since: i64) -> bool {
        let later = |by: &str, at: &str| {
            by.eq_ignore_ascii_case(reader) && clock::parse(at).is_some_and(|at| at > since)
        };
        self.pic
            .threads
            .iter()
            .chain(&self.pic.resolved_threads)
            .any(|thread| {
                if thread.comments.is_empty() {
                    return later(&thread.by, &thread.at);
                }
                thread
                    .comments
                    .iter()
                    .any(|say| !say.mine && later(&say.by, &say.at))
            })
    }

    fn approved_since(&self, reader: &str, since: i64) -> bool {
        self.pic.reviews.iter().any(|review| {
            review.state == "APPROVED"
                && review.by.eq_ignore_ascii_case(reader)
                && clock::parse(&review.at).is_some_and(|at| at > since)
        })
    }
}

#[cfg(test)]
#[path = "tests/readers.rs"]
mod tests;
