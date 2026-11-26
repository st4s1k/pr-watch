use prw_core::log;
use prw_core::pass::PassEvent;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::Failure;
use prw_pr::engine::Ctx;

use crate::holds::Hold;
use crate::pass::ReviewPass;
use crate::screen::Screen;

pub(crate) const REASON: &str = "network";
const LAST_LINES: usize = 12;
const GONE: [&str; 7] = [
    "connection error",
    "request timed out",
    "enotfound",
    "econnreset",
    "etimedout",
    "econnrefused",
    "fetch failed",
];

pub struct NetCut;

impl NetCut {
    fn cut_off(lines: &[String]) -> bool {
        let tail: Vec<String> = lines
            .iter()
            .map(|line| {
                line.to_lowercase()
                    .trim_start_matches([' ', '⎿', '⏺', '│'])
                    .to_string()
            })
            .filter(|line| !line.trim().is_empty())
            .collect();
        let tail = &tail[tail.len().saturating_sub(LAST_LINES)..];
        let gone = |line: &&String| {
            line.starts_with("unable to connect to api")
                || line.starts_with("api error")
                    && (line.contains("unable to connect to api")
                        || GONE.iter().any(|words| line.contains(words)))
        };
        tail.iter()
            .rfind(gone)
            .is_some_and(|line| !line.contains("retrying"))
    }

    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        for key in ReviewPass::keys_in(ctx, "running")? {
            let pass = ReviewPass::of(&key);
            let Some(id) = pass.session(ctx)? else {
                continue;
            };
            if !Self::cut_off(&Screen::lines(state_dir, &id)) {
                continue;
            }
            pass.advance(ctx, PassEvent::Pause, Who::App)?;
            pass.resume_next(ctx, Some(""))?;
            let hold = Hold {
                reason: REASON.into(),
                since: ctx.now,
                until: None,
                limit: None,
            };
            Hold::put(ctx.conn, &key, vec![hold])?;
            log::action(&format!(
            "{key}: paused by the network drop; it goes on in its session once GitHub and Claude answer"
        ));
        }
        Ok(())
    }
}
