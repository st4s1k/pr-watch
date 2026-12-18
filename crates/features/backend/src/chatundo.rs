use prw_action::action::Action;
use prw_action::wire::Args;
use prw_chat::undo::Undo;
use prw_core::config::Settings;
use prw_newticket::api::NewTicketApi;
use prw_pr::prchange::{PrChange, Reviewers};
use prw_reviews::{CommentCall, CommentEdit};
use prw_store::caller::Caller;
use prw_store::changed::Changed;
use prw_store::chat::Chat;
use prw_store::store::Db;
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
            _ => {
                let (chat, token) = (chat.clone(), token.to_string());
                Self::written(runtime, move |conn| {
                    NewTicketApi::undo(conn, &chat, &token).ok_or(Undo::Gone)
                })
            }
        }
    }

    fn written<T: Send + 'static>(
        runtime: &AppRuntime,
        job: impl FnOnce(&mut Db) -> Result<T, Undo> + Send + 'static,
    ) -> Result<T, Undo> {
        runtime
            .write_blocking(job)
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
        let dir = state_dir.clone();
        Self::written(runtime, move |conn| {
            changes
                .into_iter()
                .try_for_each(|changed| Self::shown(&dir, conn, changed))
        })?;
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
        let reads = parts
            .host_or()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let writes = parts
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
            reads,
            writes,
        }
        .undo_call(&undoing)
        .map_err(refused)?;
        let (state_dir, id) = (runtime.state_dir.clone(), id.to_string());
        let said = Self::written(runtime, move |conn| {
            let done = CommentEdit::undo_keep(conn, &pr, &id, &undoing).map_err(refused)?;
            let by = Caller::of(conn);
            done.show(conn, &state_dir, &by).map_err(refused)
        })?;
        Ok(said.trim_end().to_string())
    }

    fn shown(state_dir: &StateDir, conn: &mut Db, changed: Changed) -> Result<(), Undo> {
        let by = Caller::of(conn);
        changed
            .show(conn, state_dir, &by)
            .map_err(|why| Undo::Refused(why.line))
    }
}
