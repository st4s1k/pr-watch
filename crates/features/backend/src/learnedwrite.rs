use prw_sessions::learned::{LearnedRevision, LearnedRules};
use prw_store::store::Db;
use prw_store::DbChange;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::statedir::StateDir;

pub(crate) enum LearnedEdit {
    Replace { scope: String, text: String },
    Clear { scope: String },
    Undo { rev_id: String },
    Promote { rev_id: String, accept: bool },
}

pub(crate) struct LearnedWrite {
    pub state_dir: StateDir,
    pub edit: LearnedEdit,
}

impl DbChange for LearnedWrite {
    type Answer = Result<Option<LearnedRevision>, Failure>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        let (dir, now) = (&self.state_dir, clock::now());
        match self.edit {
            LearnedEdit::Replace { scope, text } => {
                LearnedRules::replace_text(db, dir, &scope, &text, now)
            }
            LearnedEdit::Clear { scope } => LearnedRules::clear_scope(db, dir, &scope, now),
            LearnedEdit::Undo { rev_id } => LearnedRules::undo(db, dir, &rev_id, now).map(Some),
            LearnedEdit::Promote { rev_id, accept } => {
                LearnedRules::resolve_promote(db, dir, &rev_id, accept, now)
            }
        }
    }
}
