use std::collections::BTreeMap;

use prw_core::sessions::Sessions;
use prw_pr::engine::{Ctx, PR};
use prw_pr::request::PullRequest;
use prw_sessions::owner::Owner;
use prw_sessions::sender::{Sender, Sent};
use prw_store::keep;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::rules::act::ActRule;
use crate::tell::{Listener, Tell};

const NET_FAILED: &str = "net";

pub(crate) struct Network;

impl Network {
    pub(crate) fn run(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
    ) -> Result<(), Failure> {
        let notes: BTreeMap<String, String> = keep::Keep::on(ctx.conn)
            .notes(NET_FAILED)?
            .into_iter()
            .collect();
        let names: Vec<String> = notes.keys().cloned().collect();
        PullRequest::each(ctx, &names, |ctx, name| {
            Self::tell(ctx, state_dir, sessions, name, &notes[name])
        })
    }

    fn tell(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        name: &str,
        error: &str,
    ) -> Result<(), Failure> {
        let (key, step) = name.rsplit_once('/').unwrap_or((name, ""));
        let seen = keep::Keep::on(ctx.conn).picture_at(PR, key)?;
        if !ActRule::network_note_due(seen, ctx.now) {
            return Ok(());
        }
        if let Listener::Hears(session) = Tell::listener(ctx.conn, key).map_err(Owner::unread)? {
            let text = format!("PR Watch: GitHub answers again. Finish the {step} of {key}, it failed with: {error}");
            let sent = Sender::new(state_dir, sessions)
                .send(&session, &text)
                .map_err(|why| usage(format!("{} was not told: {why}", session.id)))?;
            if let Sent::NotNow(_) = sent {
                return Ok(());
            }
        }
        keep::Keep::on(ctx.conn).note_del(NET_FAILED, name)
    }
}
