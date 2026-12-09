use std::fmt::Write as _;

use prw_action::action::{Parsed, ReviewQueue};
use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::githost::GitHost;
use prw_core::notifier::Notifier;
use prw_core::programs::Programs;
use prw_core::sessions::Sessions;
use prw_pr::engine::Ctx;
use prw_types::failure::{refused, Reply};
use prw_types::statedir::StateDir;

use crate::press::{Press, Said};

pub struct QueueParts<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
    pub programs: &'a dyn Programs,
    pub claude: &'a dyn Provider,
    pub notifier: &'a dyn Notifier,
    pub host: Option<&'a dyn GitHost>,
    pub git: Option<&'a dyn Git>,
}

pub struct QueueWord<'a> {
    parts: QueueParts<'a>,
}

impl<'a> QueueWord<'a> {
    pub fn of(parts: QueueParts<'a>) -> Self {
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
        let p = &self.parts;
        let mut press = Press::of(p.state_dir, p.sessions, p.programs, p.claude, p.notifier)
            .with_account(p.host);
        if let Some(host) = p.host {
            press = press.with_github(host, host, host, p.git);
        }
        match said? {
            ReviewQueue::Now { pr, auto } => {
                if auto {
                    Self::line(press.auto(ctx, &pr, true))?;
                }
                Self::line(press.now(ctx, &pr))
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
