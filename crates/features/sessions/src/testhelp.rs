use std::path::Path;

use prw_core::safefile::SafeFile;
use prw_core::session::Kind;
use prw_store::store::Db;
use prw_types::SessionId;

use crate::record::Record;
use crate::Error;

pub struct TestSessions;

impl TestSessions {
    pub fn yours(claude_dir: &Path, name: &str) -> std::io::Result<()> {
        let folder = claude_dir.join("sessions");
        std::fs::create_dir_all(&folder)?;
        let listed = serde_json::json!({
            "pid": std::process::id(),
            "sessionId": "c1",
            "cwd": "/w",
            "name": name,
        });
        SafeFile::write(&folder.join("1.json"), listed.to_string().as_bytes())
    }

    pub fn damaged_ended(conn: &mut Db, id: &SessionId) -> Result<(), Error> {
        let ended = Record {
            kind: Kind::Fix,
            pr: "shop#9".into(),
            ..Record::new(id.clone())
        };
        Record::claim(conn, &ended, false)?;
        conn.write(|tx| {
            tx.exec(
                "UPDATE sessions SET state = 'ended', kind = 'unread' WHERE id = ?1",
                [id],
            )
        })?;
        Ok(())
    }
}
