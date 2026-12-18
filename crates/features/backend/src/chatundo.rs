use prw_action::action::Action;
use prw_action::wire::Args;
use prw_chat::undo::Undo;
use prw_core::config::Settings;
use prw_newticket::api::NewTicketApi;
use prw_pr::prchange::{PrChange, Reviewers};
use prw_reviews::{CommentCall, CommentEdit, Undoing};
use prw_store::caller::Caller;
use prw_store::changed::Changed;
use prw_store::chat::Chat;
use prw_store::store::Db;
use prw_store::DbChange;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::cardbuttons::{CardButtons, Pressing};
use crate::presslane::PressLane;
use crate::runtime::AppRuntime;

const PRESS: &str = "press";
const PR_EDIT: &str = "pr-edit";
const COMMENT: &str = "undo-comment";

pub(crate) struct ChatUndo;

impl ChatUndo {
    pub(crate) fn run(runtime: &AppRuntime, chat: &Chat, token: &str) -> Result<String, Undo> {
        match token.split_once(' ') {
            Some((PRESS, _)) => Self::press(runtime, token),
            Some((PR_EDIT, _)) => Self::pr_edit(runtime, token),
            Some((COMMENT, which)) => Self::comment(runtime, which),
            _ => Self::written(
                runtime,
                Undone::Draft {
                    chat: chat.clone(),
                    token: token.to_string(),
                },
            ),
        }
    }

    fn written(runtime: &AppRuntime, undone: Undone) -> Result<String, Undo> {
        let write = UndoWrite {
            state_dir: runtime.state_dir.clone(),
            undone,
        };
        runtime
            .write_blocking(write)
            .map_err(|why| Undo::Refused(why.to_string()))?
    }

    fn args(token: &str) -> Result<Args, Undo> {
        let raw: Vec<String> = token.split(' ').map(str::to_string).collect();
        Args::parse(&raw).map_err(|_| Undo::Gone)
    }

    fn press(runtime: &AppRuntime, token: &str) -> Result<String, Undo> {
        let args = Self::args(token)?;
        let words = args.words();
        let Some(Action::Button(Ok(button))) = Action::parse(&words, &args) else {
            return Err(Undo::Gone);
        };
        if button.undo().is_none() {
            return Err(Undo::Gone);
        }
        let key = CardButtons::flight_key(&button);
        let _guard = match key {
            Some(key) => Some(
                runtime
                    .inflight
                    .try_enter(&key)
                    .ok_or_else(|| Undo::Refused(format!("{key}: already running")))?,
            ),
            None => None,
        };
        let pressing = Pressing {
            state_dir: &runtime.state_dir,
            parts: &*runtime.parts,
            reg: &runtime.registry,
        };
        let pressed = CardButtons::run_in(&PressLane::on(runtime), &pressing, button)
            .map_err(|why| Undo::Refused(why.line))?;
        let Some((ok, body)) = pressed else {
            return Err(Undo::Gone);
        };
        let message = body["message"].as_str().unwrap_or_default().to_string();
        if ok {
            Ok(message)
        } else {
            Err(Undo::Refused(message))
        }
    }

    fn pr_edit(runtime: &AppRuntime, token: &str) -> Result<String, Undo> {
        let (state_dir, parts) = (&runtime.state_dir, &*runtime.parts);
        let args = Self::args(token)?;
        let words = args.words();
        let Some(Action::PrEdit(Ok(pr))) = Action::parse(&words, &args) else {
            return Err(Undo::Gone);
        };
        let repo = pr
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo(&name))
            .ok_or(Undo::Gone)?;
        let reads = parts
            .host_or()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let writes = parts
            .host_or()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let (changes, outcome) = PrChange {
            repo: &repo,
            pr: &pr,
            reads,
            writes,
        }
        .apply(args.flag("--base"), &Reviewers::of(&args));
        let said = if changes.is_empty() {
            format!("{pr}: nothing to change")
        } else {
            format!("{pr} edited")
        };
        Self::written(runtime, Undone::PrEdit { changes })?;
        outcome.map_err(|why| Undo::Refused(why.line))?;
        Ok(said)
    }

    fn comment(runtime: &AppRuntime, which: &str) -> Result<String, Undo> {
        let [key, id, mark] = which.split(' ').collect::<Vec<_>>()[..] else {
            return Err(Undo::Gone);
        };
        let pr: PrKey = key.parse().map_err(|_| Undo::Gone)?;
        let mark = mark.parse().map_err(|_| Undo::Gone)?;
        let repo = pr
            .repo_name()
            .and_then(|name| Settings::of(&runtime.state_dir).repo(&name))
            .ok_or(Undo::Gone)?;
        let parts = &*runtime.parts;
        let host = parts
            .host_or()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let refused = |why: Failure| Undo::Refused(why.line);
        let conn = runtime
            .reader()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let undoing = CommentEdit::undo_plan(&conn, &pr, id, mark)
            .map_err(refused)?
            .ok_or(Undo::Gone)?;
        drop(conn);
        CommentCall {
            repo: &repo,
            pr: &pr,
            id,
            host,
        }
        .undo_call(&undoing)
        .map_err(refused)?;
        let id = id.to_string();
        let said = Self::written(runtime, Undone::Comment { pr, id, undoing })?;
        Ok(said.trim_end().to_string())
    }
}

enum Undone {
    Draft {
        chat: Chat,
        token: String,
    },
    PrEdit {
        changes: Vec<Changed>,
    },
    Comment {
        pr: PrKey,
        id: String,
        undoing: Undoing,
    },
}

struct UndoWrite {
    state_dir: StateDir,
    undone: Undone,
}

impl UndoWrite {
    fn refused(why: Failure) -> Undo {
        Undo::Refused(why.line)
    }
}

impl DbChange for UndoWrite {
    type Answer = Result<String, Undo>;

    fn apply(self, db: &mut Db) -> Self::Answer {
        let by = Caller::of(db);
        match self.undone {
            Undone::Draft { chat, token } => {
                NewTicketApi::undo(db, &chat, &token).ok_or(Undo::Gone)
            }
            Undone::PrEdit { changes } => {
                for changed in changes {
                    changed
                        .show(db, &self.state_dir, &by)
                        .map_err(Self::refused)?;
                }
                Ok(String::new())
            }
            Undone::Comment { pr, id, undoing } => {
                let done = CommentEdit::undo_keep(db, &pr, &id, &undoing).map_err(Self::refused)?;
                done.show(db, &self.state_dir, &by).map_err(Self::refused)
            }
        }
    }
}
