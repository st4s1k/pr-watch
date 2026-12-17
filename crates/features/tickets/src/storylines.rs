use prw_core::ticketboard::TicketBoard;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::branches::PrefetchedBranches;
use crate::mergedlines::MergedLines;
use crate::storyfollow::StoryFollow;

pub(crate) struct StoryLines<'a> {
    pub state_dir: &'a StateDir,
    pub now: i64,
}

impl StoryLines<'_> {
    pub(crate) fn follow(
        &self,
        conn: &Db,
        board: &dyn TicketBoard,
        data: &Value,
        branches: Option<&PrefetchedBranches<'_>>,
    ) -> Vec<String> {
        let mut lines = StoryFollow {
            state_dir: self.state_dir,
        }
        .follow(conn, board, data, branches.map(|one| one.by_repo));
        lines.extend(
            MergedLines {
                state_dir: self.state_dir,
                now: self.now,
            }
            .follow(conn, board, data),
        );
        lines
    }
}
