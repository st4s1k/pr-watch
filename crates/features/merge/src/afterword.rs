use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::mergeafter::MergeAfter;
use prw_pr::picture::Picture;
use prw_sessions::record::Record;
use prw_store::claimed::Claims;
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::{SessionId, TicketKey};

const NONE: &str = "none";

pub struct AfterWord;

impl AfterWord {
    fn holder(ctx: &Ctx, key: &str, picture: &Picture) -> Result<(), Failure> {
        let Some(record) = prw_errors::Report::session()
            .and_then(|id| id.parse::<SessionId>().ok())
            .and_then(|id| Record::get(ctx.conn, &id).ok().flatten())
        else {
            return Ok(());
        };
        let holds = if record.pr.is_empty() {
            let own = record.key.ticket();
            picture.ticket.as_ref().is_some_and(|ticket| {
                own == Some(ticket) || Claims(ctx.conn).story_of(ticket).as_ref() == own
            })
        } else {
            record.pr == key
        };
        if holds {
            return Ok(());
        }
        let held = if record.pr.is_empty() {
            record.key.to_string()
        } else {
            record.pr
        };
        Err(refused(format!(
            "{} holds {held}, not {key}",
            prw_errors::Report::caller()
        )))
    }

    fn target(ctx: &Ctx, at: &str, key: &str) -> Result<Option<String>, Failure> {
        if key == NONE {
            return Ok(None);
        }
        if key.parse::<PrKey>().is_ok() {
            if key == at {
                return Err(refused(format!("{at} cannot merge after itself")));
            }
            if Picture::kept(ctx.conn, key).is_none() {
                return Err(refused(format!("PR Watch does not know {key}")));
            }
            return Ok(Some(key.to_string()));
        }
        key.parse::<TicketKey>()
            .map(|ticket| Some(ticket.as_str().to_string()))
            .map_err(|_| {
                usage(format!(
                    "{key} is no ticket or PR key: say a key such as ABC-12, a PR such as repo#12, or none"
                ))
            })
    }

    pub fn run(ctx: &mut Ctx, pr: &PrKey, key: &str) -> Result<String, Failure> {
        let at = pr.to_string();
        let target = Self::target(ctx, &at, key)?;
        let Some(picture) = Picture::kept(ctx.conn, &at) else {
            return Err(refused(format!("PR Watch does not know {at}")));
        };
        Self::holder(ctx, &at, &picture)?;
        let Some(target) = target else {
            MergeAfter::clear(ctx.conn, &at)?;
            log::action(&format!("{at}: merges after no ticket"));
            return Ok(format!("{at} merges after no ticket now\n"));
        };
        MergeAfter::add(ctx.conn, &at, &target)?;
        log::action(&format!("{at}: merges after {target}"));
        Ok(format!("{at} merges after {target}: the card shows it\n"))
    }
}
