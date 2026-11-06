//! Updates: the look for a new release (`check`), its install (`apply`: the app swapped between two checks after its
//! archive's SHA-256 and signature are checked, or a git checkout fast-forwarded to the release's tag), the automatic
//! update (`auto`, tried by `tick` between checks), What's new and the saved state. A job the release changes (a session
//! at work) is asked, waited for, finished or stopped (`hold`). Each update is one line in actions.log.
mod apply;
mod appswap;
mod auto;
mod here;
mod hold;
mod lock;
mod look;
mod notes;
mod quick;
mod releases;
mod saved;
mod skilledits;
mod time;
mod version;
mod whatsnew;

pub use apply::{apply, merge_installed};
pub use auto::{auto, tick};
pub use look::{check, look_now, status};
pub use version::newer;
pub use whatsnew::answer as whatsnew;

/// True when this copy is the desktop app: after an update `prw serve` ends and starts again from the new app.
pub fn swapped_app() -> bool {
    here::Here::find().is_ok_and(|here| here.app.is_some())
}

/// The release this copy is: the app's `VERSION`, or the newest release tag of a checkout; "unknown" when neither.
/// `PRW_VERSION` fixes it for tests, as `PRW_NOW` fixes the time.
pub fn running_version() -> String {
    if let Some(fixed) = std::env::var("PRW_VERSION").ok().filter(|v| !v.is_empty()) {
        return fixed;
    }
    here::Here::find()
        .map(|here| here.version(here.git().ok().as_ref()))
        .unwrap_or_else(|_| "unknown".into())
}

/// Where this copy's docs are read: `https://<host>/<owner>/<repo>/blob/main/docs`, from the app's own `UPSTREAM` or the
/// checkout's remote; empty when this copy is on no GitHub, so a page links to no docs rather than to a dead address.
pub fn docs_base() -> String {
    let git = prw_core::git::Git::find().ok();
    here::Here::find()
        .ok()
        .and_then(|here| here.upstream(git.as_ref()))
        .map_or_else(String::new, |(host, repo)| {
            format!("https://{host}/{repo}/blob/main/docs")
        })
}
