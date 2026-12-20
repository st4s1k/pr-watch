use prw_answers::refusal::Refusal;
use prw_answers::sessions::ExportTarget;
use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::prkey::PrKey;

pub(crate) struct Asked;

impl Asked {
    pub(crate) fn pick(conn: &Db, target: &ExportTarget) -> Result<Record, Refusal> {
        let pr = target
            .repo
            .parse()
            .ok()
            .zip(target.pr.map(prw_types::PrNumber::new))
            .map(|(repo, number)| PrKey::new(repo, number).to_string())
            .unwrap_or_default();
        let session = target.session.as_str();
        let ticket = target.ticket.as_str();
        let yours = |one: &Record| !target.mine || one.kind == prw_core::session::Kind::Mine;
        let all = Record::all(conn).map_err(|why| Refusal::failed(why.to_string()))?;
        all.into_iter()
            .find(|one| {
                (!session.is_empty()
                    && (one.id.as_str() == session
                        || one
                            .conversation
                            .as_ref()
                            .is_some_and(|conv| conv.as_str() == session)))
                    || (session.is_empty() && !pr.is_empty() && one.pr == pr)
                    || (session.is_empty()
                        && pr.is_empty()
                        && !ticket.is_empty()
                        && one.key.to_string() == ticket
                        && yours(one))
            })
            .ok_or_else(|| Refusal::not_found("nothing to reopen: no session was started for it"))
    }
}
