use prw_action::action::Action;
use prw_action::wire::Args;
use prw_chat::undo::Undo;
use prw_core::config::Settings;
use prw_newticket::api::NewTicketApi;
use prw_pr::engine::Ctx;
use prw_pr::prchange::{PrChange, Reviewers};
use prw_reviews::CommentEdit;
use prw_store::caller::Caller;
use prw_store::changed::Changed;
use prw_store::chat::Chat;
use prw_store::registry::Registry;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::cardbuttons::CardButtons;
use crate::parts::BackendParts;

const PRESS: &str = "press";
const PR_EDIT: &str = "pr-edit";
const COMMENT: &str = "undo-comment";

pub(crate) struct ChatUndo;

impl ChatUndo {
    pub(crate) fn run(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        conn: &mut Db,
        chat: &Chat,
        token: &str,
    ) -> Result<String, Undo> {
        match token.split_once(' ') {
            Some((PRESS, _)) => Self::press(state_dir, registry, parts, conn, token),
            Some((PR_EDIT, _)) => Self::pr_edit(state_dir, parts, conn, token),
            Some((COMMENT, which)) => Self::comment(state_dir, parts, conn, which),
            _ => NewTicketApi::undo(conn, chat, token).ok_or(Undo::Gone),
        }
    }

    fn args(token: &str) -> Result<Args, Undo> {
        let raw: Vec<String> = token.split(' ').map(str::to_string).collect();
        Args::parse(&raw).map_err(|_| Undo::Gone)
    }

    fn press(
        state_dir: &StateDir,
        registry: &Registry,
        parts: &dyn BackendParts,
        conn: &mut Db,
        token: &str,
    ) -> Result<String, Undo> {
        let args = Self::args(token)?;
        let words = args.words();
        let Some(Action::Button(Ok(button))) = Action::parse(&words, &args) else {
            return Err(Undo::Gone);
        };
        if button.undo().is_none() {
            return Err(Undo::Gone);
        }
        let mut ctx = Ctx::new(conn, registry, state_dir, &Settings::of(state_dir));
        let Some((ok, body)) = CardButtons::run(&mut ctx, state_dir, parts, button) else {
            return Err(Undo::Gone);
        };
        let message = body["message"].as_str().unwrap_or_default().to_string();
        if ok {
            Ok(message)
        } else {
            Err(Undo::Refused(message))
        }
    }

    fn pr_edit(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        conn: &mut Db,
        token: &str,
    ) -> Result<String, Undo> {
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
        for changed in changes {
            Self::shown(state_dir, conn, changed)?;
        }
        outcome.map_err(|why| Undo::Refused(why.line))?;
        Ok(said)
    }

    fn comment(
        state_dir: &StateDir,
        parts: &dyn BackendParts,
        conn: &mut Db,
        which: &str,
    ) -> Result<String, Undo> {
        let [key, id, mark] = which.split(' ').collect::<Vec<_>>()[..] else {
            return Err(Undo::Gone);
        };
        let pr: PrKey = key.parse().map_err(|_| Undo::Gone)?;
        let mark = mark.parse().map_err(|_| Undo::Gone)?;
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
        let done = CommentEdit {
            conn,
            repo: &repo,
            pr: &pr,
            id,
            reads,
            writes,
        }
        .undo(mark)
        .map_err(|why| Undo::Refused(why.line))?
        .ok_or(Undo::Gone)?;
        let by = Caller::of(conn);
        let said = done
            .show(conn, state_dir, &by)
            .map_err(|why| Undo::Refused(why.line))?;
        Ok(said.trim_end().to_string())
    }

    fn shown(state_dir: &StateDir, conn: &mut Db, changed: Changed) -> Result<(), Undo> {
        let by = Caller::of(conn);
        changed
            .show(conn, state_dir, &by)
            .map_err(|why| Undo::Refused(why.line))
    }
}
