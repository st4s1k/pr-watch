use prw_action::action::Button;
use prw_core::log::{self, Logs};
use prw_pr::engine::Ctx;
use prw_settings::prauto::PrAuto;
use prw_store::caller::Caller;
use prw_store::keep;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

use crate::act::Act;
use crate::pass::ReviewPass;
use crate::queue::Entry;

pub struct PrAutoSet<'a> {
    pub key: &'a str,
    pub author: &'a str,
    pub mine: bool,
}

impl PrAutoSet<'_> {
    pub fn set(&self, ctx: &mut Ctx, state_dir: &StateDir, on: bool) -> Result<(), Failure> {
        let key = self.key;
        let old = PrAuto::of(ctx.conn, &ctx.settings, key, self.author, self.mine).on;
        keep::Keep::on(ctx.conn).put_switch(key, PrAuto::SWITCH, on)?;
        if old != on {
            let (old, new) = (Button::on_word(old), Button::on_word(on));
            let by = Caller::of(ctx.conn).by();
            let line = format!("card switch: Auto review for {key}: {old} → {new} ({by})");
            Logs::new(state_dir).line(log::SETTINGS, &line);
        }
        let waits = ReviewPass::of(key).state(ctx)?.as_deref() == Some("queued");
        let asked = Entry::get(ctx.conn, key)?.is_some_and(|entry| entry.asked.is_some());
        if !on && waits && !asked {
            Act::drop_queued(ctx, key)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/prautoset.rs"]
mod tests;
