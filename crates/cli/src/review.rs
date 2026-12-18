use prw_action::action::{Parsed, Pass, ReviewQueue};
use prw_action::wire::Args;
use prw_pr::engine::Ctx;
use prw_reviews::{PassWord, QueueWord, ReviewParts};
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;

pub struct ReviewWords<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub args: &'a Args,
}

impl ReviewWords<'_> {
    fn parts(&self) -> ReviewParts<'_> {
        let adapters = self.adapters;
        let board = adapters.board();
        ReviewParts {
            state_dir: self.state_dir,
            host: adapters.host(),
            git: adapters.git(),
            board: board.signed_in().then_some(board),
            sessions: adapters.sessions(),
            programs: adapters.programs(),
            claude: adapters.claude(),
            notifier: adapters.notifier(),
            resolve_login: true,
            include_mine: false,
        }
    }

    pub fn queue(&self, ctx: &mut Ctx<'_>, said: Parsed<ReviewQueue>) -> Reply {
        QueueWord::of(self.parts()).run(ctx, said)
    }

    pub fn pass(&self, ctx: &mut Ctx<'_>, said: Parsed<Pass>) -> Reply {
        let adapters = self.adapters;
        PassWord::of(
            self.parts(),
            adapters.host_or().err(),
            adapters.git_or().err(),
            self.args,
        )
        .run(ctx, said)
    }
}
