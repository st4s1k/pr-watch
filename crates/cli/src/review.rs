use prw_action::action::{Parsed, Pass, ReviewQueue};
use prw_action::wire::Args;
use prw_pr::engine::Ctx;
use prw_reviews::{PassParts, PassWord, QueueParts, QueueWord};
use prw_types::failure::Reply;
use prw_types::statedir::StateDir;

use crate::adapters::Adapters;

pub struct ReviewWords<'a> {
    pub state_dir: &'a StateDir,
    pub adapters: &'a Adapters,
    pub args: &'a Args,
}

impl ReviewWords<'_> {
    pub fn queue(&self, ctx: &mut Ctx<'_>, said: Parsed<ReviewQueue>) -> Reply {
        let adapters = self.adapters;
        QueueWord::of(QueueParts {
            state_dir: self.state_dir,
            sessions: adapters.sessions(),
            programs: adapters.programs(),
            claude: adapters.claude(),
            notifier: adapters.notifier(),
            host: adapters.host(),
            git: adapters.git(),
        })
        .run(ctx, said)
    }

    pub fn pass(&self, ctx: &mut Ctx<'_>, said: Parsed<Pass>) -> Reply {
        let adapters = self.adapters;
        PassWord::of(
            PassParts {
                state_dir: self.state_dir,
                sessions: adapters.sessions(),
                programs: adapters.programs(),
                host: adapters.host_or(),
                git: adapters.git_or(),
                board: adapters.board(),
            },
            self.args,
        )
        .run(ctx, said)
    }
}
