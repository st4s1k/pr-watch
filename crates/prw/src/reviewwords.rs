//! The words of the review queue: `prw review-now <repo> <pr>`, `prw review-stop <repo> <pr>` and `prw queue-order
//! [<repo>#<pr> ... | --auto]`. The call is parsed in prw-core (`ReviewQueue`). They say what the page's presses say,
//! in one line; what they do is in prw-reviews.
use prw_core::action::{Parsed, ReviewQueue};
use prw_core::wire::{refused, Reply};
use prw_reviews::{Press, Said};

use crate::app::App;

pub struct ReviewWords<'a> {
    pub(crate) app: &'a App,
}

impl ReviewWords<'_> {
    fn line(said: Said) -> Reply {
        if said.ok {
            Ok(format!("{}\n", said.message))
        } else {
            Err(refused(said.message))
        }
    }

    /// Do one word of the review queue. A call in a wrong shape says its line once the db is open.
    pub fn run(&self, said: Parsed<ReviewQueue>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        match said? {
            ReviewQueue::Now(pr) => Self::line(Press::now(&mut ctx, state_dir, &pr)),
            ReviewQueue::Stop(pr) => Self::line(Press::stop(&mut ctx, state_dir, &pr)),
            ReviewQueue::Reset => Self::line(Press::order(&mut ctx, state_dir, &[], true, None)),
            ReviewQueue::Listed => Ok(Press::listed(&ctx, state_dir)
                .iter()
                .map(|key| format!("{key}\n"))
                .collect()),
            ReviewQueue::Order(keys) => {
                Self::line(Press::order(&mut ctx, state_dir, keys, false, None))
            }
        }
    }
}
