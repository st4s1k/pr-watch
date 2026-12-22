use prw_store::store::AsRx;
use prw_types::SessionId;

use crate::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hosted {
    pub id: SessionId,
    pub host: Option<SessionId>,
}

impl Hosted {
    pub fn ended_chat(conn: &impl AsRx, id: &SessionId) -> Result<Option<Hosted>, Error> {
        let host = conn.as_rx().query_opt(
            "SELECT NULLIF(host, '') FROM sessions
             WHERE id = ?1 AND state = 'ended' AND 'chat' IN (kind, job)",
            [id],
            |row| row.get(0),
        )?;
        Ok(host.map(|host| Hosted {
            id: id.clone(),
            host,
        }))
    }
}
