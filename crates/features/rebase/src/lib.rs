//! Behind main and conflicts. Behind main is owned by the app: with Auto-rebase on, the PR's worktree is rebased on its
//! base's head and pushed with a lease; a conflict `git rerere` knows is replayed, else the PR moves to Conflicts with
//! main. Conflicts with main is owned by the conflict session (kind conflict, pr-conflict) when Solve conflicts is on:
//! its words `prw conflicts-solved` and `prw conflicts-call`. A rebase runs only in Behind main, after the owner before
//! it is done: staged fixes and a push come first. Each check trial-merges your open PRs into their base.
//!
//! A rebase is left alone, never overwritten, when the branch has someone else's commits, your own checkout holds
//! unpushed or unsaved work, or the repo's check command fails (`guards`); it waits while gh is logged in as another
//! account, outside the working hours (Auto-rebase only) and for its turn (`turn`: one rebase at a time). What it did
//! last is kept for the card (`result`); a skip is tried again only once the PR's head or its base's moves. A push is
//! followed by one comment (`note`), the private review carried over when no patch changed (`pushed`, `linemap`) and one line to the
//! ticket's session (`result`). A PR past its state's limit is read again from its sessions, its folder and GitHub, and
//! moves when they say another state (`reread`).
mod act;
mod attempt;
pub mod conflict;
mod error;
mod guards;
mod linemap;
mod note;
pub mod now;
mod pushed;
pub mod rebase;
mod reread;
pub mod result;
mod retarget;
mod start;
mod told;
mod trial;
mod turn;
mod unsaved;

pub use act::register;
pub use error::Error;
pub use unsaved::Worktree;
