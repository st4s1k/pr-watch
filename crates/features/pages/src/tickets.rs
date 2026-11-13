//! What Settings asks of the tickets: the instructions Claude gets, the Start in my session pick and the Jira moves.
//! The server hands over the functions, so these pages never depend on the tickets' crate.

use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::Value;

use crate::Handed;

/// What a change of an instruction or the pick answers: done, or why not.
pub type Done = Result<(), Handed>;

/// The tickets' words these pages call, each a plain function.
#[derive(Clone, Copy)]
pub struct Tickets {
    /// `{items, repos, skills, mine}`: the instructions as listed, the watched repos and the skills to pick.
    pub instructions: fn(&StateDir) -> Value,
    pub add_instruction: fn(&StateDir, &Value) -> Done,
    pub edit_instruction: fn(&StateDir, &Value) -> Done,
    pub remove_instruction: fn(&StateDir, &Value) -> Done,
    /// The pick of Start in my session.
    pub choose_mine: fn(&StateDir, &Value) -> Done,
    /// The Jira statuses, kept or read again (`true`): `{names, projects, rows, at}`.
    pub jira_moves: fn(&StateDir, &mut Connection, bool) -> Value,
}
