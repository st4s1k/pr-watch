use std::path::{Path, PathBuf};
use std::time::Duration;

use prw_core::git::Git;
use prw_core::here::{Here, BUILT_FOR};
use prw_core::log;
use prw_core::process::{self, Failed};
use prw_errors::Report;
use prw_store::power::Power;
use prw_types::clock;
use prw_types::statedir::StateDir;
use prw_types::version::Version;
use serde_json::json;

use crate::between::Between;
use crate::lock::Lock;
use crate::saved::Saved;
use crate::time::{self, Window};
use crate::Error;

pub const CHECKOUT_APP: &str = "PRW_CHECKOUT_APP";

const BUILD_LIMIT: Duration = Duration::from_secs(3600);

trait Builder {
    fn build(&self, checkout: &Path, app: &Path) -> Result<(), Error>;
}

struct BuildApp;

impl Builder for BuildApp {
    fn build(&self, checkout: &Path, app: &Path) -> Result<(), Error> {
        let script = checkout.join("bin/build-app.sh");
        let args = ["--link".as_ref(), app.as_os_str()];
        process::run_script(&script, &args, BUILD_LIMIT, 15)
            .map(drop)
            .map_err(|failed| match failed {
                Failed::Halted(why) | Failed::Reach { why, .. } | Failed::Said(why) => {
                    Error::Build(why)
                }
                Failed::TimedOut => Error::BuildTimedOut,
            })
    }
}

pub struct Rebuild<'a> {
    pub state_dir: &'a StateDir,
    pub here: &'a Here,
    pub git: &'a dyn Git,
}

impl Rebuild<'_> {
    pub fn run(&self) -> bool {
        let Some(app) = std::env::var_os(CHECKOUT_APP).map(PathBuf::from) else {
            return false;
        };
        if self.here.app.is_some() || Power::of(self.state_dir).is_off() {
            return false;
        }
        let dir = &self.here.dir;
        let Some(release) = self
            .git
            .newest_tag(dir)
            .filter(|tag| Version::is_release(tag))
        else {
            return false;
        };
        self.matched(dir, &app, BUILT_FOR, &release, &BuildApp)
    }

    fn matched(
        &self,
        checkout: &Path,
        app: &Path,
        built_for: Option<&str>,
        release: &str,
        builder: &dyn Builder,
    ) -> bool {
        if built_for == Some(release) {
            return false;
        }
        let state_dir = self.state_dir;
        let tried = &Saved(state_dir).read()["rebuildTried"];
        let at = (tried["release"] == release)
            .then(|| tried["at"].as_str().and_then(clock::parse))
            .flatten();
        if time::window(false, at, clock::now()) != Window::Open {
            return false;
        }
        let Some(_lock) = Lock::take(state_dir) else {
            return false;
        };
        if !(Between { state_dir }).wait() {
            return false;
        }
        Saved(state_dir).remember(
            json!({"rebuildTried": {"release": release, "at": clock::stamp(clock::now())}}),
        );
        match builder.build(checkout, app) {
            Ok(()) => {
                log::action(&format!("rebuilt the checkout's prw for {release}"));
                true
            }
            Err(why) => {
                let mut report = Report::new(
                    "updates",
                    "error",
                    &format!("PR Watch's program was not rebuilt for {release}"),
                );
                report.detail = Some(why.to_string());
                report.fix_hint =
                    Some("The old program keeps running. It is tried again in 30 min.".into());
                report.send(state_dir);
                false
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/rebuild.rs"]
mod tests;
