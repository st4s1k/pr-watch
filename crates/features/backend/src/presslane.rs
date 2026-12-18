use std::fmt::Display;

use prw_core::config::Settings;
use prw_pr::engine::Ctx;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

use crate::error::{Read, Write};
use crate::runtime::AppRuntime;

pub(crate) struct PressLane<'a> {
    pub runtime: &'a AppRuntime,
}

impl<'a> PressLane<'a> {
    pub(crate) fn on(runtime: &'a AppRuntime) -> Self {
        Self { runtime }
    }

    pub(crate) fn read<T>(&self, job: impl FnOnce(&mut Ctx) -> T) -> Result<T, Read> {
        let mut conn = self.runtime.reader()?;
        let state_dir = &self.runtime.state_dir;
        let mut ctx = Ctx::new(
            &mut conn,
            &self.runtime.registry,
            state_dir,
            &Settings::of(state_dir),
        );
        Ok(job(&mut ctx))
    }

    #[track_caller]
    pub(crate) fn write<T: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Ctx) -> T + Send + 'static,
    ) -> Result<T, Write> {
        let state_dir = self.runtime.state_dir.clone();
        let registry = std::sync::Arc::clone(&self.runtime.registry);
        self.runtime.write_blocking(move |conn| {
            let mut ctx = Ctx::new(conn, &registry, &state_dir, &Settings::of(&state_dir));
            job(&mut ctx)
        })
    }

    pub(crate) fn guarded(&self, pr: &PrKey, run: impl FnOnce() -> (u16, Value)) -> (u16, Value) {
        let key = pr.to_string();
        let _guard = if pr.number().get() > 0 {
            match self.runtime.inflight.try_enter(&key) {
                Some(guard) => Some(guard),
                None => {
                    return (
                        409,
                        json!({"ok": false, "message": format!("{key}: already running")}),
                    );
                }
            }
        } else {
            None
        };
        run()
    }

    pub(crate) fn crashed(why: impl Display) -> (u16, Value) {
        (500, json!({"ok": false, "message": why.to_string()}))
    }
}

#[cfg(test)]
#[path = "tests/presses.rs"]
mod tests;
