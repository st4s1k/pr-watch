//! A PR past its state's limit is read again from the world, once a stay: its sessions and its folder (gathered by
//! `prw_push::world`), GitHub in the picture (`World::reread` decides). It moves when they say another state, and nothing
//! parks. A PR it did not move, with no living owner, gets one look by the watch (`Judge::wake_key`); with the 3 looks
//! of 12 hours used it goes to Your call. A park a limit wrote before this read is lifted first.
use prw_core::check::Round;
use prw_core::config::Settings;
use prw_core::door;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PR};
use prw_pr::pictures::Pictures;
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::reread::Reread as Said;
use prw_push::world::WorldOf;
use prw_push::yourcall::YourCall;
use prw_sessions::judge::{Judge, KeyLook};

/// How the line of a park at a limit ended, before a limit read the key again.
const OLD_PARK: &str = " minutes: parked";

/// The read again, as a step of the check.
pub(crate) struct Reread;

impl Reread {
    pub(crate) fn run(round: &mut Round) {
        let keys: Vec<String> = Pictures::found(round.found)
            .iter()
            .map(|picture| picture.key.clone())
            .collect();
        let state_dir = round.state_dir;
        let ctx = &mut Ctx::of(round);
        for key in keys {
            if let Err(why) = Self::each(ctx, state_dir, &key) {
                log::action(&format!(
                    "{}: read again at its limit: {}",
                    PrKey::shown_of(&key),
                    why.line
                ));
            }
        }
    }

    fn each(ctx: &mut Ctx, state_dir: &StateDir, key: &str) -> Result<(), Failure> {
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
        let due = Said::due(ctx.conn, ctx.reg, PR, key, ctx.auto_fix, &settings, ctx.now)?;
        let Some((kept, def)) = due else {
            return Ok(());
        };
        let pr = PullRequest::load(ctx, key)?;
        let pr_key: PrKey = key.parse()?;
        let world = WorldOf(&pr_key).read(ctx, def.owner.session(), kept.since);
        let found = world.reread(&pr, ctx)?;
        let mut line = format!(
            "{}: read again at its limit: {}",
            PrKey::shown_of(key),
            found.words
        );
        let mut looking = false;
        if let Some(to) = found.to {
            let why = format!("read again at its limit: {}", found.words);
            let mut moved = pr.enter(ctx, to, Who::App, &why)?;
            PullRequest::take_waiting(ctx, key, &mut moved)?;
            if to == Pr::YourCall {
                YourCall::note_the_fact(ctx, key)?;
            }
            line.push_str(&format!(", moved to {}", ctx.word(to.id())));
        } else if !world.owner_alive {
            let (said, again) = Self::look(ctx, state_dir, key, &kept.state, &found.words);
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

    /// The look by the watch at a PR the read did not move: one start, or Your call when the key had its looks of 12
    /// hours. The words are what the line of the read adds, and whether the PR is read again when the look is over (a
    /// look started, or failed to start).
    fn look(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        state: &str,
        found: &str,
    ) -> (String, bool) {
        let state = ctx.word(state);
        let look = KeyLook {
            tbl: PR,
            key,
            state: &state,
            found,
        };
        let started = Judge {
            state_dir,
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
