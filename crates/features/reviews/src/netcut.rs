use prw_core::log;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_store::pass::PassEvent;
use prw_types::failure::Failure;

use crate::goeson::GoesOn;
use crate::holds::{Hold, Reason};
use crate::pass::ReviewPass;
use crate::screen::Screen;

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

    pub fn run(ctx: &mut Ctx, screen: &Screen) -> Result<(), Failure> {
        for key in ReviewPass::free_in(ctx, "running")? {
            let pass = ReviewPass::of(&key);
            let Some(id) = pass.session(ctx)? else {
                continue;
            };
            if !Self::cut_off(&screen.lines(&id)) {
                continue;
            }
            pass.advance(ctx, PassEvent::Pause, Who::App)?;
            pass.resume_next(ctx, Some(&GoesOn::First))?;
            let hold = Hold {
                reason: Reason::Network,
                since: ctx.now,
                until: None,
                limit: None,
            };
            Hold::put(ctx.conn, &key, vec![hold])?;
            log::action(&format!(
            "{key}: paused by the network drop; it goes on in its session once GitHub and the AI provider answer"
        ));
        }
        Ok(())
    }
}
