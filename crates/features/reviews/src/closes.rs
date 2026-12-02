use prw_core::programs::HostPrograms;
use prw_core::session::client::Client;
use prw_core::session::sessionhost::SessionHost;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, Failure};
use prw_core::{keep, log};
use prw_pr::debate::Debate;
use prw_pr::engine::Ctx;
use prw_pr::items::ItemRow;
use prw_sessions::{end::End, record::Record};

use crate::pass::ReviewPass;

const ENDED: &str = "private-ended";

pub struct Close;

pub struct Holder {
    pub id: String,
    kind: Kind,
    state: &'static str,
    at: i64,
}

impl Holder {
    pub fn card(&self) -> serde_json::Value {
        serde_json::json!({
            "session": self.id, "state": self.state,
            "at": prw_core::clock::stamp(self.at),
        })
    }

    fn at_work(&self) -> bool {
        matches!(self.state, "working" | "waits_for_approval")
    }

    pub fn takes_worker(&self, paused: &[String], pr: &str) -> bool {
        self.kind != Kind::Review
            || (self.state != "open_in_terminal" && !paused.iter().any(|key| key == pr))
    }
}

impl Close {
    pub fn pass_ended(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_put(ENDED, key, &ctx.now.to_string())
    }

    pub fn pass_began(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(ENDED, key)
    }

    fn ended(ctx: &Ctx, key: &str) -> Result<Option<i64>, Failure> {
        Ok(keep::Keep::on(ctx.conn)
            .note_get(ENDED, key)?
            .and_then(|at| at.parse::<i64>().ok()))
    }

    fn busy(session: &Record, ended: i64) -> bool {
        matches!(session.state.as_str(), "working" | "waits_for_approval")
            && session.event_at > ended
    }

    fn fresh(session: &Record, ended: i64) -> bool {
        ended < session.began
            && (session.state == "starting"
                || (session.state == "working" && session.event_at == 0))
    }

    fn attached(state_dir: &StateDir, session: &Record) -> bool {
        Client::new(state_dir)
            .info(&session.host)
            .is_ok_and(|info| info["attached"] == true)
    }

    fn held(state_dir: &StateDir, session: &Record, ended: i64) -> bool {
        Self::busy(session, ended) || Self::attached(state_dir, session)
    }

    pub fn blocked(state_dir: &StateDir, session: &Record, ended: i64) -> Option<&'static str> {
        if session.kind == Kind::Review {
            return if Self::busy(session, ended) || Self::fresh(session, ended) {
                Some("working")
            } else {
                Self::attached(state_dir, session).then_some("open_in_terminal")
            };
        }
        match session.state.as_str() {
            "idle" if !session.line.waits.is_empty() => Some("waits_for_answer"),
            "idle" => Self::attached(state_dir, session).then_some("open_in_terminal"),
            "waits_for_approval" => Some("waits_for_approval"),
            _ => Some("working"),
        }
    }

    pub fn replace(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        id: &str,
    ) -> Result<bool, Failure> {
        let Some(session) = Record::get(ctx.conn, id)
            .map_err(refused)?
            .filter(|session| session.pr == key)
        else {
            return Ok(false);
        };
        let ended = Self::ended(ctx, key)?.unwrap_or_default();
        if Self::blocked(state_dir, &session, ended).is_some() {
            return Ok(false);
        }
        End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
            .close(ctx.conn, &session)
            .map_err(refused)?;
        let short = crate::short::Kind::of(ctx.conn, key).map(|(kind, _)| kind.noun);
        log::action(&format!(
            "{key}: {id} closed: {}",
            Self::why_closed(session.kind, short)
        ));
        Ok(true)
    }

    fn why_closed(kind: Kind, short: Option<&str>) -> String {
        match (kind, short) {
            (Kind::Review, Some(noun)) => format!("replaced by the {noun}"),
            (Kind::Review, None) => "replaced by a newer review".into(),
            _ => "its job ended, the review starts".into(),
        }
    }

    pub fn holders(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Vec<Holder>, Failure> {
        let ended = Self::ended(ctx, key)?.unwrap_or_default();
        Ok(Record::holding(ctx.conn, key, "", Kind::Review)
            .map_err(refused)?
            .into_iter()
            .filter_map(|session| {
                Self::blocked(state_dir, &session, ended).map(|state| Holder {
                    kind: session.kind,
                    state,
                    at: if session.event_at > 0 {
                        session.event_at
                    } else {
                        session.began
                    },
                    id: session.id,
                })
            })
            .collect())
    }

    pub fn at_work(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<bool, Failure> {
        let paused = ReviewPass::keys_in(ctx, "paused")?;
        Ok(Self::holders(ctx, state_dir, key)?
            .iter()
            .any(|holder| holder.at_work() && holder.takes_worker(&paused, key)))
    }

    pub fn holder(ctx: &Ctx, state_dir: &StateDir, key: &str) -> Result<Option<Holder>, Failure> {
        Ok(Self::holders(ctx, state_dir, key)?.into_iter().next())
    }

    pub fn check(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
        let Some(ended) = Self::ended(ctx, key)? else {
            return Ok(());
        };
        let Some(session) = Record::of_pr(ctx.conn, key)
            .map_err(refused)?
            .filter(|session| session.kind == Kind::Review)
        else {
            return Ok(());
        };
        if ended < session.began {
            return Ok(());
        }
        if Self::held(state_dir, &session, ended)
            || !ctx.picture(key)?.mine
            || !ItemRow::open_findings(ctx, key)?.is_empty()
            || !Debate::of(key).debating(ctx)?.is_empty()
        {
            return Ok(());
        }
        End::of(state_dir, &SessionHost::new(state_dir), &HostPrograms)
            .close(ctx.conn, &session)
            .map_err(refused)?;
        log::action(&format!("{key}: {} closed: nothing to answer", session.id));
        Ok(())
    }

    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        for session in Record::live(ctx.conn).map_err(refused)? {
            if session.kind == Kind::Review && !session.pr.is_empty() {
                Self::check(ctx, state_dir, &session.pr)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/closes.rs"]
mod tests;
