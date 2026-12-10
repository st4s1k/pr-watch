use prw_sessions::record::Record;
use prw_store::store::Db;
use prw_types::prkey::PrKey;
use serde_json::{json, Value};

pub(crate) type Refused = (u16, String);

pub(crate) fn refuse(code: u16, message: &(impl ToString + ?Sized)) -> Refused {
    (code, message.to_string())
}

pub(crate) fn said(code: u16, message: &str) -> (u16, Value) {
    (code, json!({"ok": false, "message": message}))
}

pub(crate) struct Asked<'a>(&'a Value);

impl<'a> Asked<'a> {
    pub(crate) fn of(request: &'a Value) -> Self {
        Self(request)
    }

    pub(crate) fn pick(&self, conn: &Db) -> Result<Record, Refused> {
        let number = match &self.0["pr"] {
            Value::Number(number) => number.as_u64().map(prw_types::PrNumber::new),
            Value::String(number) => number.parse().ok(),
            _ => None,
        };
        let pr = self.0["repo"]
            .as_str()
            .and_then(|repo| repo.parse().ok())
            .zip(number)
            .map(|(repo, number)| PrKey::new(repo, number).to_string())
            .unwrap_or_default();
        let ticket = self.0["ticket"].as_str().unwrap_or_default();
        let session = self.0["session"].as_str().unwrap_or_default();
        let yours =
            |one: &Record| self.0["mine"] != true || one.kind == prw_core::session::Kind::Mine;
        let all = Record::all(conn).map_err(|why| refuse(500, &why))?;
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
            .ok_or_else(|| refuse(404, "nothing to reopen: no session was started for it"))
    }
}
