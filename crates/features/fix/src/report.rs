use prw_core::config::Settings;
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_pr::waiting::Tally;
use prw_push::post::Post;
use prw_sessions::event::Event;
use prw_sessions::record::{Line, Record};
use prw_store::keep;
use prw_types::failure::{refused, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

const STEPS: [&str; 2] = ["replies", "description"];

pub struct Report;

impl Report {
    pub fn now(
        ctx: &mut Ctx,
        id: &str,
        text: &str,
        waits: Option<(&str, &str)>,
    ) -> Result<String, Failure> {
        let session_id: prw_types::SessionId = id
            .parse()
            .map_err(|_| refused(format!("{id} is no session of PR Watch")))?;
        Record::get(ctx.conn, &session_id)
            .map_err(refused)?
            .ok_or_else(|| refused(format!("{id} is no session of PR Watch")))?;
        let (waits, on) = waits.unwrap_or_default();
        let line = Line {
            doing: Event::one_line(text),
            waits: waits.into(),
            on: on.into(),
            at: if text.is_empty() { 0 } else { ctx.now },
        };
        Record::set_line(ctx.conn, &session_id, &line).map_err(refused)?;
        Ok(match (text.is_empty(), waits.is_empty()) {
            (true, _) => format!("{id}: line cleared\n"),
            (false, true) => format!("{id}: {}\n", line.doing),
            (false, false) => format!("{id}: {}; waits for {waits} ({on})\n", line.doing),
        })
    }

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

    pub fn post_replies(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        post: Post,
    ) -> Result<String, Failure> {
        let key = pr.to_string();
        PullRequest::load(ctx, &key)?;
        let repo = pr.repo();
        let watched = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .ok_or_else(|| refused(format!("{repo} is not a watched repo")))?;
        let before = Tally::of(ctx, state_dir, &key)?;
        let sent = post.due(ctx, &watched, &key);
        Ok(format!("{key}: {}\n", Self::says(&before, sent)))
    }

    fn says(before: &Tally, sent: usize) -> String {
        let mut parts = Vec::new();
        match (before.posted, &before.posted_at) {
            (0, _) => {}
            (1, Some(time)) => parts.push(format!("1 reply was posted at {time}")),
            (1, None) => parts.push("1 reply was posted".to_string()),
            (many, Some(time)) => {
                parts.push(format!("{many} replies were posted, the last at {time}"));
            }
            (many, None) => parts.push(format!("{many} replies were posted")),
        }
        match before.due {
            0 => parts.push("none is due".into()),
            due if sent >= due => parts.push(format!("{sent} of {due} due replies posted")),
            due => parts.push(format!(
                "{sent} of {due} due replies posted, see ticket-workflow waiting for the rest"
            )),
        }
        if before.next_check > 0 {
            parts.push(match before.next_check {
                1 => "1 posts at the next check".into(),
                many => format!("{many} post at the next check"),
            });
        }
        if before.written > 0 {
            parts.push(format!("{} wait for a push", before.written));
        }
        parts.join(", ")
    }
}

#[cfg(test)]
#[path = "tests/report.rs"]
mod tests;
