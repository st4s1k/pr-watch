//! Pushing, owned by the app: the fixes a session staged are folded into the PR's one commit and pushed with a lease
//! on the head its owner read; a lost lease pushes nothing and the PR goes back to In review. The replies the session
//! wrote are posted in their threads after the push, and its note as one comment in the conversation. A PR's worktree
//! is the place the fix is made, and it goes once the PR ended and no session runs there. No session pushes: it stages
//! and says "fixes staged".
mod act;
pub mod checkout;
pub mod fixes;
pub mod lease;
pub mod local;
pub mod nopush;
pub mod note;
pub mod post;
pub mod predit;
pub mod push;
pub mod reply;
mod reread;
pub mod stopped;
mod told;
pub mod waiting;

use prw_core::check::Place;
use prw_core::table::Registry;

/// Auto-push acts at each check, in its turn among the switches.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::Push, act::run);
}
