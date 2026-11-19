//! What the fix session reports about its work: the line its card shows (`prw now`), a step that failed on the network
//! (`prw net-failed`) and the replies GitHub did not take (`prw post-replies`).

use prw_core::config::Settings;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_push::post::Post;
use prw_push::waiting::Tally;
use prw_sessions::event::Event;
use prw_sessions::record::{Line, Record};

/// The steps that can fail on the network.
const STEPS: [&str; 2] = ["replies", "description"];

/// The fix session's reports.
pub struct Report;

impl Report {
    /// `prw now`: the live line of the session `id`; `waits` and `on` say what it waits for and on whom. Empty text clears it.
    pub fn now(
        ctx: &mut Ctx,
        id: &str,
        text: &str,
        waits: Option<(&str, &str)>,
    ) -> Result<String, Failure> {
        Record::get(ctx.conn, id)
            .map_err(refused)?
            .ok_or_else(|| refused(format!("{id} is no session of PR Watch")))?;
        let (waits, on) = waits.unwrap_or_default();
        let line = Line {
            doing: Event::one_line(text),
            waits: waits.into(),
            on: on.into(),
            at: if text.is_empty() { 0 } else { ctx.now },
        };
        Record::set_line(ctx.conn, id, &line).map_err(refused)?;
        Ok(match (text.is_empty(), waits.is_empty()) {
            (true, _) => format!("{id}: line cleared\n"),
            (false, true) => format!("{id}: {}\n", line.doing),
            (false, false) => format!("{id}: {}; waits for {waits} ({on})\n", line.doing),
        })
    }

    /// `prw net-failed <step> <error>`: kept, and the session is told once when GitHub answers again.
    pub fn net_failed(
        ctx: &mut Ctx,
        pr: &PrKey,
        step: &str,
        error: &str,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        if !STEPS.contains(&step) {
            return Err(refused(format!("{step} is no step: {}", STEPS.join(", "))));
        }
        keep::Keep::on(ctx.conn).note_put("net", &format!("{key}/{step}"), error)?;
        Ok(format!(
            "{key}: {step} failed on the network, you are told when GitHub answers again\n"
        ))
    }

    /// `prw post-replies`: the replies that are due and not posted go up now.
    pub fn post_replies(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let repo = pr.repo();
        let watched = Settings::of(state_dir)
            .repo(repo)
            .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
        let before = Tally::of(ctx.conn, &key)?;
        let sent = Post::due(ctx, &watched, &key);
        Ok(format!("{key}: {}\n", Self::says(&before, sent)))
    }

    /// What `prw post-replies` found and what comes next: `before` is how the PR's replies stood, `sent` how many went up.
    fn says(before: &Tally, sent: usize) -> String {
        let mut parts = Vec::new();
        match (before.posted, &before.posted_at) {
            (0, _) => {}
            (1, Some(time)) => parts.push(format!("1 reply was posted at {time}")),
            (1, None) => parts.push("1 reply was posted".to_string()),
            (many, Some(time)) => {
                parts.push(format!("{many} replies were posted, the last at {time}"))
            }
            (many, None) => parts.push(format!("{many} replies were posted")),
        }
        match before.due {
            0 => parts.push("none is due".into()),
            due if sent >= due => parts.push(format!("{sent} of {due} due replies posted")),
            due => parts.push(format!(
                "{sent} of {due} due replies posted, see prw waiting for the rest"
            )),
        }
        if before.written > 0 {
            parts.push(format!("{} wait for a push", before.written));
        }
        parts.join(", ")
    }
}
