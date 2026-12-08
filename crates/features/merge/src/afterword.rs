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

    pub fn run(ctx: &mut Ctx, pr: &PrKey, key: &str) -> Result<String, Failure> {
        let at = pr.to_string();
        let ticket = (key != NONE)
            .then(|| key.parse::<TicketKey>())
            .transpose()
            .map_err(|_| {
                usage(format!(
                    "{key} is no ticket key: say a key such as ABC-12, or none"
                ))
            })?;
        let Some(picture) = Picture::kept(ctx.conn, &at) else {
            return Err(refused(format!("PR Watch does not know {at}")));
        };
        Self::holder(ctx, &at, &picture)?;
        let Some(ticket) = ticket else {
            MergeAfter::clear(ctx.conn, &at)?;
            log::action(&format!("{at}: merges after no ticket"));
            return Ok(format!("{at} merges after no ticket now\n"));
        };
        MergeAfter::add(ctx.conn, &at, ticket.as_str())?;
        log::action(&format!("{at}: merges after {ticket}"));
        Ok(format!("{at} merges after {ticket}: the card shows it\n"))
    }
}
