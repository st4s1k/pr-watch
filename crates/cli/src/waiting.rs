use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_pr::waiting::Tally;
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;

pub struct WaitingWord;

impl WaitingWord {
    pub fn run(
        ctx: &Ctx,
        state_dir: &StateDir,
        key: &str,
        extra: impl IntoIterator<Item = String>,
    ) -> Reply {
        PullRequest::load(ctx, key)?;
        let mut lines = Tally::lines(ctx, state_dir, key)?;
        lines.extend(extra);
        if lines.is_empty() {
            lines.push("nothing waits".into());
        }
        Ok(lines.join("\n") + "\n")
    }
}
