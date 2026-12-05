use std::fmt::Display;
use std::fmt::Write as _;

use prw_core::branches::Branches;
use prw_core::check::Round;
use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::git::Git;
use prw_core::gitcli::GitCli;
use prw_core::github::Github;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::call::REREAD_WHY;
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::Pictures;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::reread::Reread as Said;
use prw_push::world::WorldOf;
use prw_push::yourcall::YourCall;
use prw_sessions::judge::{Judge, KeyLook};

const OLD_PARK: &str = " minutes: parked";

pub(crate) struct Reread<'a> {
    pub(crate) state_dir: &'a StateDir,
    pub(crate) git: &'a dyn Git,
    pub(crate) branches: &'a dyn Branches,
}

impl Reread<'_> {
    fn no_tool(why: impl Display) {
        log::action(&format!("read again at its limit: {why}"));
    }

    pub(crate) fn run(round: &mut Round) {
        let git = match GitCli::find() {
            Ok(git) => git,
            Err(why) => return Self::no_tool(why),
        };
        let github = match Github::find() {
            Ok(github) => github,
            Err(why) => return Self::no_tool(why),
        };
        let reread = Reread {
            state_dir: round.state_dir,
            git: &git,
            branches: &github,
        };
        let keys: Vec<String> = Pictures::found(round.found)
            .iter()
            .map(|picture| picture.key.clone())
            .collect();
        let ctx = &mut Ctx::of(round);
        for key in keys {
            if let Err(why) = reread.each(ctx, &key) {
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
            sessions: &SessionHost::new(self.state_dir),
            programs: &HostPrograms,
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
                .send(ctx);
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
