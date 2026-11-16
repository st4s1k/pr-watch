//! A PR past its state's limit is read again from the world, once a stay: its sessions and its folder (gathered by
//! `prw_push::world`), GitHub in the picture (`World::reread` decides). It moves when they say another state, and nothing parks. A park a limit
//! wrote before this read is lifted first.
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
use prw_pr::request::PullRequest;
use prw_pr::reread::Reread as Said;
use prw_push::world::WorldOf;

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
        if let Some(kept) = door::read(ctx.conn, PR, key)? {
            if kept.parked && kept.why.ends_with(OLD_PARK) {
                door::ParkedLine {
                    tbl: PR,
                    key,
                    line: &kept.why,
                }
                .unpark(ctx.conn)?;
            }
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
        if let Some(to) = found.to {
            let why = format!("read again at its limit: {}", found.words);
            let mut moved = pr.enter(ctx, to, Who::App, &why)?;
            PullRequest::take_waiting(ctx, key, &mut moved)?;
            line.push_str(&format!(", moved to {}", ctx.word(to.id())));
        }
        Said::keep(ctx.conn, PR, key, kept.since, &found.words)?;
        log::action(&line);
        Ok(())
    }
}
