use prw_core::action::{Parsed, ReviewQueue};
use prw_core::wire::{refused, Reply};
use prw_reviews::{Press, Said};
use std::fmt::Write as _;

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

    pub fn run(&self, said: Parsed<ReviewQueue>) -> Reply {
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        match said? {
            ReviewQueue::Now(pr) => Self::line(Press::now(&mut ctx, state_dir, &pr)),
            ReviewQueue::Stop(pr) => Self::line(Press::stop(&mut ctx, state_dir, &pr)),
            ReviewQueue::Reset => Self::line(Press::order(&mut ctx, state_dir, &[], true, None)),
            ReviewQueue::Listed => {
                Ok(Press::listed(&ctx, state_dir)
                    .iter()
                    .fold(String::new(), |mut out, key| {
                        let _ = writeln!(out, "{key}");
                        out
                    }))
            }
            ReviewQueue::Order(keys) => {
                Self::line(Press::order(&mut ctx, state_dir, keys, false, None))
            }
        }
    }
}
