use prw_action::action::{Parsed, ReviewQueue};
use prw_reviews::{Press, Said};
use prw_types::failure::{refused, Reply};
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
        let adapters = self.app.adapters();
        let mut press = Press::of(
            state_dir,
            adapters.sessions(),
            adapters.programs(),
            adapters.claude(),
            adapters.notifier(),
        )
        .with_account(adapters.account());
        if let (Some(reads), Some(writes), Some(branches)) =
            (adapters.reads(), adapters.writes(), adapters.branches())
        {
            press = press.with_github(reads, writes, branches, adapters.git());
        }
        match said? {
            ReviewQueue::Now { pr, auto } => {
                if auto {
                    Self::line(press.auto(&mut ctx, &pr, true))?;
                }
                Self::line(press.now(&mut ctx, &pr))
            }
            ReviewQueue::Stop(pr) => Self::line(press.stop(&mut ctx, &pr)),
            ReviewQueue::Reset => Self::line(press.order(&mut ctx, &[], true, None)),
            ReviewQueue::Listed => {
                Ok(press
                    .listed(&ctx)
                    .iter()
                    .fold(String::new(), |mut out, key| {
                        let _ = writeln!(out, "{key}");
                        out
                    }))
            }
            ReviewQueue::Order(keys) => Self::line(press.order(&mut ctx, keys, false, None)),
        }
    }
}
