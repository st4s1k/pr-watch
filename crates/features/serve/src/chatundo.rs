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
use prw_store::store::Connection;
use prw_types::prkey::PrKey;

use crate::app::Shared;
use crate::cardbuttons::CardButtons;

const PRESS: &str = "press";
const PR_EDIT: &str = "pr-edit";
const COMMENT: &str = "undo-comment";

pub(crate) struct ChatUndo;

impl ChatUndo {
    pub(crate) fn run(
        shared: &Shared,
        conn: &mut Connection,
        chat: &Chat,
        token: &str,
    ) -> Result<String, Undo> {
        match token.split_once(' ') {
            Some((PRESS, _)) => Self::press(shared, conn, token),
            Some((PR_EDIT, _)) => Self::pr_edit(shared, conn, token),
            Some((COMMENT, which)) => Self::comment(shared, conn, which),
            _ => NewTicketApi::undo(conn, chat, token).ok_or(Undo::Gone),
        }
    }

    fn args(token: &str) -> Result<Args, Undo> {
        let raw: Vec<String> = token.split(' ').map(str::to_string).collect();
        Args::parse(&raw).map_err(|_| Undo::Gone)
    }

    fn press(shared: &Shared, conn: &mut Connection, token: &str) -> Result<String, Undo> {
        let args = Self::args(token)?;
        let words = args.words();
        let Some(Action::Button(Ok(button))) = Action::parse(&words, &args) else {
            return Err(Undo::Gone);
        };
        if button.undo().is_none() {
            return Err(Undo::Gone);
        }
        let mut ctx = Ctx::new(
            conn,
            &shared.registry,
            &shared.state_dir,
            &Settings::of(&shared.state_dir),
        );
        let Some((ok, body)) =
            CardButtons::run(&mut ctx, &shared.state_dir, &*shared.parts, button)
        else {
            return Err(Undo::Gone);
        };
        let message = body["message"].as_str().unwrap_or_default().to_string();
        if ok {
            Ok(message)
        } else {
            Err(Undo::Refused(message))
        }
    }

    fn pr_edit(shared: &Shared, conn: &mut Connection, token: &str) -> Result<String, Undo> {
        let args = Self::args(token)?;
        let words = args.words();
        let Some(Action::PrEdit(Ok(pr))) = Action::parse(&words, &args) else {
            return Err(Undo::Gone);
        };
        let repo = pr
            .repo_name()
            .and_then(|name| Settings::of(&shared.state_dir).repo(&name))
            .ok_or(Undo::Gone)?;
        let reads = shared
            .parts
            .reads_or()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let writes = shared
            .parts
            .writes_or()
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
            Self::shown(shared, conn, changed)?;
        }
        outcome.map_err(|why| Undo::Refused(why.line))?;
        Ok(said)
    }

    fn comment(shared: &Shared, conn: &mut Connection, which: &str) -> Result<String, Undo> {
        let [key, id, mark] = which.split(' ').collect::<Vec<_>>()[..] else {
            return Err(Undo::Gone);
        };
        let pr: PrKey = key.parse().map_err(|_| Undo::Gone)?;
        let mark = mark.parse().map_err(|_| Undo::Gone)?;
        let repo = pr
            .repo_name()
            .and_then(|name| Settings::of(&shared.state_dir).repo(&name))
            .ok_or(Undo::Gone)?;
        let reads = shared
            .parts
            .reads_or()
            .map_err(|why| Undo::Refused(why.to_string()))?;
        let writes = shared
            .parts
            .writes_or()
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
            .show(conn, &shared.state_dir, &by)
            .map_err(|why| Undo::Refused(why.line))?;
        Ok(said.trim_end().to_string())
    }

    fn shown(shared: &Shared, conn: &mut Connection, changed: Changed) -> Result<(), Undo> {
        let by = Caller::of(conn);
        changed
            .show(conn, &shared.state_dir, &by)
            .map_err(|why| Undo::Refused(why.line))
    }
}
