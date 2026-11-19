//! What a rebase last did to a PR of yours, kept for its card: pushed (`rebased`) or left alone (`skipped`, with why),
//! and told in one line to the ticket's session, so it never rebases the same branch at once. The card shows the result
//! while it is about the PR's head. A skip is tried again only when the PR's head or its base's moves (`due`); the
//! last five pushes PR Watch made are kept across later results.

use prw_core::clock;
use prw_core::config::Settings;
use prw_core::keep;
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::{record::Record, tell::Tell};
use serde::{Deserialize, Serialize};

use crate::guards::Skip;

/// The note that keeps it, by PR key.
const KEPT: &str = "rebase-result";
/// The pushes kept.
const PUSHES: usize = 5;

/// A rebase's last result. `state` is `rebased` or `skipped`.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Last {
    pub state: String,
    pub why: String,
    pub text: String,
    pub detail: String,
    pub at: String,
    /// The PR's head the rebase started from, the head of the base it was on, and the head it pushed.
    pub head: String,
    pub main: String,
    pub new_head: String,
    /// The name of the base it was rebased on.
    pub base: String,
    /// The private review moved to the new head with it.
    pub carried: bool,
    /// Whether the PR's patches stayed the same through the rebase: true, false, or null when git could not tell.
    pub patches: Option<bool>,
    /// PR Watch's pushes of the PR, oldest first: the head before, the head after, the base's head.
    pub pushes: Vec<[String; 3]>,
}

/// A rebase that pushed: `picture` is the PR as the rebase read it, `onto` the head of `base` it moved onto.
pub struct Rebased<'a> {
    pub picture: &'a Picture,
    pub base: &'a str,
    pub onto: &'a str,
    pub new_head: &'a str,
    /// What the card says, whether the patches stayed the same, and whether the private review moved with the PR.
    pub text: String,
    pub patches: Option<bool>,
    pub carried: bool,
    /// The line the ticket's session hears.
    pub told: String,
}

impl Last {
    pub fn read(ctx: &Ctx, key: &str) -> Option<Last> {
        let kept = keep::Keep::on(ctx.conn)
            .note_get(KEPT, key)
            .ok()
            .flatten()?;
        serde_json::from_str(&kept).ok()
    }

    fn put(ctx: &mut Ctx, key: &str, last: &Last) -> Result<(), Failure> {
        let kept = serde_json::to_string(last).unwrap_or_default();
        keep::Keep::on(ctx.conn).note_put(KEPT, key, &kept)
    }

    fn started(ctx: &Ctx, key: &str, head: &str, main: &str) -> Last {
        Last {
            head: head.into(),
            main: main.into(),
            at: clock::stamp(ctx.now),
            pushes: Self::read(ctx, key)
                .map(|last| last.pushes)
                .unwrap_or_default(),
            ..Last::default()
        }
    }

    /// The rebase of `picture` was left alone: the card says "not rebased: <text>".
    pub fn skipped(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        picture: &Picture,
        skip: &Skip,
    ) -> Result<(), Failure> {
        let mut last = Self::started(ctx, &picture.key, &picture.head, &picture.tip);
        last.state = "skipped".into();
        last.why = skip.why.into();
        last.text = format!("not rebased: {}", skip.text);
        last.detail = skip.detail.clone();
        Self::put(ctx, &picture.key, &last)?;
        let again = if skip.why == "lease" && Settings::of(state_dir).auto_rebase() {
            "PR Watch tries again at its next check"
        } else {
            "yours to do"
        };
        let line = format!(
            "PR Watch did not rebase {}: {}, {again}",
            picture.key, skip.text
        );
        Self::tell_ticket(ctx, state_dir, picture, &line);
        Ok(())
    }

    /// False while the last result is a skip of this very head against this very base: a skip is tried again only once
    /// either moves. A base head not read yet (`tip` empty) is always due.
    pub fn due(ctx: &Ctx, picture: &Picture) -> bool {
        let Some(last) = Self::read(ctx, &picture.key) else {
            return true;
        };
        !(last.state == "skipped"
            && !picture.tip.is_empty()
            && last.head == picture.head
            && last.main == picture.tip)
    }

    // The one line to the ticket's session after PR Watch rebased its PR or left it alone, so the session never rebases the
    // same branch at once. Auto-fix's rule holds: only while the PR's Auto-fix is on, never to a session you stopped
    // telling.
    /// Tell the live plan or build session of the PR's ticket `line`. A word that did not arrive is only logged.
    fn tell_ticket(ctx: &Ctx, state_dir: &StateDir, picture: &Picture, line: &str) {
        let key = picture.key.as_str();
        let Some(session) = Record::of_ticket(ctx.conn, &picture.ticket)
            .ok()
            .flatten()
            .filter(|session| {
                session.state != "ended" && !Tell::of(&session.id, key).stopped(ctx.conn)
            })
        else {
            return;
        };
        if !keep::Keep::on(ctx.conn)
            .switch(key, "auto_fix")
            .ok()
            .flatten()
            .unwrap_or(true)
        {
            return;
        }
        if let Err(why) = Tell::send(state_dir, &session, line) {
            log::action(&format!(
                "{key}: the session {} was not told of the rebase: {why}",
                session.id
            ));
        }
    }
}

impl Rebased<'_> {
    /// Keep the push as the PR's last result, with the last five pushes, and tell the ticket's session.
    pub fn keep(self, ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let (key, head) = (self.picture.key.as_str(), self.picture.head.as_str());
        let mut last = Last::started(ctx, key, head, self.onto);
        last.state = "rebased".into();
        last.text = self.text;
        last.new_head = self.new_head.into();
        last.base = self.base.into();
        last.carried = self.carried;
        last.patches = self.patches;
        last.pushes
            .push([head.into(), self.new_head.into(), self.onto.into()]);
        let from = last.pushes.len().saturating_sub(PUSHES);
        last.pushes.drain(..from);
        Last::put(ctx, key, &last)?;
        Last::tell_ticket(ctx, state_dir, self.picture, &self.told);
        Ok(())
    }
}
