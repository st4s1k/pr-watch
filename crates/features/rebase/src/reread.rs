use std::fmt::Write as _;

use prw_core::cli::provider::Provider;
use prw_core::config::Settings;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_core::table::Who;
use prw_core::ticketboard::TicketBoard;
use prw_pr::call::REREAD_WHY;
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::Pictures;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::reread::Reread as Said;
use prw_push::world::WorldOf;
use prw_push::yourcall::YourCall;
use prw_sessions::judge::{Judge, KeyLook};
use prw_store::check::Round;
use prw_store::checkouts::Checkouts;
use prw_store::door;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

const OLD_PARK: &str = " minutes: parked";

pub struct Reread<'a> {
    pub state_dir: &'a StateDir,
    pub git: &'a dyn Git,
    pub branches: &'a dyn GitHost,
    pub reads: &'a dyn GitHost,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub jira: Option<&'a dyn TicketBoard>,
}

impl Reread<'_> {
    pub fn run(&self, round: &mut Round) {
        let keys: Vec<String> = Pictures::found(round.found)
            .iter()
            .map(|picture| picture.key.clone())
            .collect();
        let ctx = &mut Ctx::of(round);
        for key in keys {
            if ctx.reg.is_running(&key) {
                continue;
            }
            if let Err(why) = self.each(ctx, &key) {
                log::action(&format!(
                    "{}: read again at its limit: {}",
                    PrKey::shown_of(&key),
                    why.line
                ));
            }
        }
    }

    fn each(&self, ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        let state_dir = self.state_dir;
        if let Some(kept) = door::Kept::read(ctx.conn, PR, key)? {
            if kept.parked && kept.why.ends_with(OLD_PARK) {
                door::ParkedLine {
                    tbl: PR,
                    key,
                    line: &kept.why,
                }
                .unpark(ctx.conn)?;
            }
        }
        if Judge::watching(ctx.conn, key) {
            return Ok(());
        }
        let settings = Settings::of(state_dir);
        let due = Said::due(
            ctx.conn,
            ctx.reg,
            PR,
            key,
            ctx.auto_work.fix,
            &settings,
            ctx.now,
        )?;
        let Some((kept, def)) = due else {
            return Ok(());
        };
        let pr = PullRequest::load(ctx, key)?;
        let pr_key: PrKey = key.parse()?;
        let world = WorldOf {
            pr: &pr_key,
            git: self.git,
            checkouts: Checkouts::new(state_dir, self.git, self.branches),
        }
        .read(ctx, def.owner.session(), kept.since);
        let found = world.reread(&pr, ctx)?;
        let mut line = format!(
            "{}: read again at its limit: {}",
            PrKey::shown_of(key),
            found.words
        );
        let mut looking = false;
        if let Some(to) = found.to {
            let why = format!("{REREAD_WHY}{}", found.words);
            let mut moved = pr.enter(ctx, to, Who::App, &why)?;
            PullRequest::take_waiting(ctx, key, &mut moved)?;
            if to == Pr::YourCall {
                YourCall::note_the_fact(ctx, key, world.unsaved > 0)?;
            }
            let _ = write!(line, ", moved to {}", ctx.word(to.id()));
        } else if !world.owner_alive {
            let (said, again) = self.look(ctx, key, &kept.state, &found.words);
            line.push_str(&said);
            looking = again;
        }
        if looking {
            Said::keep_looking(ctx.conn, PR, key, kept.since, &found.words)?;
        } else {
            Said::keep(ctx.conn, PR, key, kept.since, &found.words)?;
        }
        log::action(&line);
        Ok(())
    }

    fn look(&self, ctx: &mut Ctx, key: &str, state: &str, found: &str) -> (String, bool) {
        let state = ctx.word(state);
        let look = KeyLook {
            tbl: PR,
            key,
            state: &state,
            found,
        };
        let started = Judge {
            state_dir: self.state_dir,
            sessions: self.sessions,
            programs: self.programs,
            claude: self.claude,
            notifier: self.notifier,
            jira: self.jira,
            conn: &mut *ctx.conn,
        }
        .wake_key(&look, ctx.now);
        match started {
            Ok(true) => (", the watch looks at it".into(), true),
            Ok(false) => {
                let because = format!("the watch looked at it {}", Judge::limit_words());
                let sent = YourCall {
                    key,
                    job: "",
                    word: Pr::YourCall.id(),
                    because: &because,
                    moves: true,
                }
                .send(ctx, self.git, self.branches);
                let said = match sent {
                    Ok(_) => format!(", Your call: {because}"),
                    Err(why) => format!(", not sent to Your call: {}", why.line),
                };
                (said, false)
            }
            Err(why) => (format!(", the watch did not start: {why}"), true),
        }
    }
}

#[cfg(test)]
#[path = "tests/reread.rs"]
mod tests;
