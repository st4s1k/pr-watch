use prw_core::action::{Parsed, ReviewQueue};
use prw_core::claudecli::ClaudeCli;
use prw_core::notify::HostNotifier;
use prw_core::programs::HostPrograms;
use prw_core::session::sessionhost::SessionHost;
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
        let host = SessionHost::new(state_dir);
        let press = Press::of(state_dir, &host, &HostPrograms, &ClaudeCli, &HostNotifier);
        match said? {
            ReviewQueue::Now(pr) => Self::line(press.now(&mut ctx, &pr)),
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
