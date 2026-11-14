//! A review of PR Watch's, on Opus, whose turn ended with the pass still open: one message naming what is left, two at
//! most a pass (`prw_sessions::keepgoing` holds the rules the tickets share). The open items come from the pass's
//! step: the steps from the one it is on to the last, then `end-pass` (`self-end` for a private review). None for a
//! short pass, once end-pass is on its way, while the session says it waits (`prw now --waits`) or a prompt holds its
//! window. The pass that ends idle (`hung`) is left while a message may still come.
use prw_core::config::Settings;
use prw_core::statedir::StateDir;

use prw_pr::engine::Ctx;
use prw_sessions::keepgoing::{self, Nudges};
use prw_sessions::record::{self, Record};

use crate::pass::ReviewPass;
use crate::passsteps::PRIVATE;
use crate::runs::Runs;
use crate::short::Kind;

/// The note of the messages (key: the PR): `<when the session began>:<count>:<when the last was sent>`.
const NOTE: &str = "reviewgoon";
/// A review's open items before its first step is on record.
const BEFORE: &str = "start-pass, the review's steps and end-pass";
/// What each of the six steps does, as the message says it.
const WORK: [&str; 6] = [
    "locking",
    "reading the ticket",
    "reading the code",
    "looking for problems",
    "posting comments",
    "posting the verdict",
];

/// The running passes of a check whose sessions may be told to go on: the check's context and its state folder.
pub struct Goon<'a, 'c> {
    ctx: &'a mut Ctx<'c>,
    state_dir: &'a StateDir,
}

impl<'a, 'c> Goon<'a, 'c> {
    pub fn new(ctx: &'a mut Ctx<'c>, state_dir: &'a StateDir) -> Self {
        Goon { ctx, state_dir }
    }

    /// What is open for the running pass of `key`, empty when it is owed no message.
    fn items(&self, key: &str, session: &Record) -> String {
        let ctx = &*self.ctx;
        if Kind::of(ctx.conn, key).is_some()
            || ReviewPass::of(key).end_waiting(ctx).is_some()
            || !session.line.waits.is_empty()
            || session.event == "approval"
        {
            return String::new();
        }
        let step = Runs::moves(ctx.conn, key)
            .ok()
            .and_then(|moves| moves.last().map(|(step, _)| *step));
        let Some(step) = step else {
            return BEFORE.into();
        };
        let private = ctx.picture(key).is_ok_and(|picture| picture.mine);
        let skipped = |number: &usize| private && PRIVATE.iter().any(|(skip, _)| skip == number);
        let mut left: Vec<&str> = (step..=WORK.len())
            .filter(|number| !skipped(number))
            .map(|number| WORK[number - 1])
            .collect();
        left.push(if private { "self-end" } else { "end-pass" });
        left.join(", ")
    }

    /// The running pass's live session, when it runs on Opus.
    fn on_opus(&self, key: &str) -> Option<Record> {
        let ctx = &*self.ctx;
        let id = ReviewPass::of(key).session(ctx).ok().flatten()?;
        let session = record::get(ctx.conn, &id)
            .ok()
            .flatten()
            .filter(|session| session.state != "ended")?;
        keepgoing::opus(&Settings::of(self.state_dir).model_of("full").0).then_some(session)
    }

    /// Whether a message may still come to the running pass of `key`: its items are open, it runs on Opus and the
    /// rules of `keepgoing` hold it.
    pub fn holds(&self, key: &str) -> bool {
        let Some(session) = self.on_opus(key) else {
            return false;
        };
        let nudges = Nudges { note: NOTE, key };
        !self.items(key, &session).is_empty() && nudges.holds(self.ctx.conn, &session, self.ctx.now)
    }

    /// The check's turn: one message to each running pass whose session is due.
    pub fn run(&mut self) {
        for key in ReviewPass::keys_in(self.ctx, "running").unwrap_or_default() {
            let Some(session) = self.on_opus(&key) else {
                continue;
            };
            let items = self.items(&key, &session);
            if !items.is_empty() {
                let nudges = Nudges {
                    note: NOTE,
                    key: &key,
                };
                nudges.nudge(
                    self.state_dir,
                    self.ctx.conn,
                    &session,
                    &items,
                    self.ctx.now,
                );
            }
        }
    }
}
