//! Updates: the look for a new release (`check`), its install (`apply`: the app swapped between two checks after its
//! archive's SHA-256 and signature are checked, or a git checkout fast-forwarded to the release's tag), the automatic
//! update (`auto`, tried by `tick` between checks), What's new and the saved state. A job the release changes (a session
//! at work) is asked, waited for, finished or stopped (`hold`). Each update is one line in actions.log.
mod apply;
mod appswap;
mod auto;
mod hold;
mod lock;
mod look;
mod notes;
mod quick;
mod releases;
mod saved;
mod skilledits;
mod time;
mod whatsnew;

use prw_core::here::Here;

pub use apply::{apply, merge_installed};
pub use auto::{auto, tick};
pub use look::{check, look_now, status, Saved};
pub use whatsnew::answer as whatsnew;

/// True when this copy is the desktop app: after an update `prw serve` ends and starts again from the new app.
pub fn swapped_app() -> bool {
    Here::find().is_ok_and(|here| here.app.is_some())
}

/// Where this copy's docs are read: `https://<host>/<owner>/<repo>/blob/main/docs`, from the app's own `UPSTREAM` or the
/// checkout's remote; empty when this copy is on no GitHub, so a page links to no docs rather than to a dead address.
pub fn docs_base() -> String {
    let git = prw_core::git::Git::find().ok();
    Here::find()
        .ok()
        .and_then(|here| here.upstream(git.as_ref()))
        .map_or_else(String::new, |(host, repo)| {
            format!("https://{host}/{repo}/blob/main/docs")
        })
}
