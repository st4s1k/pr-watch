use std::fmt::Write as _;

use prw_action::action::{Parsed, ReviewQueue};
use prw_pr::engine::Ctx;
use prw_types::failure::{refused, Reply};
use prw_types::AskFor;

use crate::parts::ReviewParts;
use crate::press::Said;

pub struct QueueWord<'a> {
    parts: ReviewParts<'a>,
}

impl<'a> QueueWord<'a> {
    pub fn of(parts: ReviewParts<'a>) -> Self {
        Self { parts }
    }

    fn line(said: Said) -> Reply {
        if said.ok {
            Ok(format!("{}\n", said.message))
        } else {
            Err(refused(said.message))
        }
    }

    pub fn run(&self, ctx: &mut Ctx, said: Parsed<ReviewQueue>) -> Reply {
        let press = self.parts.press();
        match said? {
            ReviewQueue::Now { pr, auto } => {
                Self::line(press.now_with(ctx, &pr, auto, AskFor::Full))
            }
            ReviewQueue::Stop(pr) => Self::line(press.stop(ctx, &pr)),
            ReviewQueue::Reset => Self::line(press.order(ctx, &[], true, None)),
            ReviewQueue::Listed => {
                Ok(press
                    .listed(ctx)
                    .iter()
                    .fold(String::new(), |mut out, key| {
                        let _ = writeln!(out, "{key}");
                        out
                    }))
            }
            ReviewQueue::Order(keys) => Self::line(press.order(ctx, keys, false, None)),
        }
    }
}
