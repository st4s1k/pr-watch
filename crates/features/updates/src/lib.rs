//! Updates: the look for a new release (`check`), its install (`apply`: the app swapped between two checks after its
//! archive's SHA-256 and signature are checked, or a git checkout fast-forwarded to the release's tag), the automatic
//! update (`auto`, tried by `tick` between checks), What's new and the saved state. Each update is one line in actions.log.
mod apply;
mod appswap;
mod auto;
mod error;
mod lock;
mod look;
mod notes;
mod quick;
mod releases;
mod saved;
mod skilledits;
mod time;
mod whatsnew;

pub use apply::{apply, merge_installed};
pub use appswap::swapped_app;
pub use auto::{auto, tick};
pub use error::Error;
pub use look::{check, docs_base, look_now, status, Saved};
pub use whatsnew::answer as whatsnew;
