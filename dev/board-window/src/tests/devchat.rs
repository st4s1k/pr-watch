use super::*;
use prw_core::session::start::{Job, Setup};
use prw_core::session::{ClientError, StartError};
use prw_core::sessions::Attaching;
use prw_store::store::{self, SCHEMA};

struct Idle;

impl Sessions for Idle {
    fn start<'a>(
        &self,
        _id: &SessionId,
        _job: &'a Job<'a>,
        _setup: &Setup,
        _command: &[String],
    ) -> Result<(), StartError> {
        Ok(())
    }
    fn send(&self, _id: &SessionId, _text: &str) -> Result<(), ClientError> {
        Ok(())
    }
    fn press(&self, _id: &SessionId, _keys: &[u8]) -> Result<(), ClientError> {
        Ok(())
    }
    fn screen(&self, _id: &SessionId) -> Result<Value, ClientError> {
        Ok(Value::Null)
    }
    fn screen_since(&self, _id: &SessionId, _since: &str) -> Result<Value, ClientError> {
        Ok(Value::Null)
    }
    fn info(&self, _id: &SessionId) -> Result<Value, ClientError> {
        Ok(Value::Null)
    }
    fn end(&self, _id: &SessionId) -> Result<(), ClientError> {
        Ok(())
    }
    fn list(&self) -> Vec<Value> {
        Vec::new()
    }
    fn resize(&self, _id: &SessionId, cols: u16, rows: u16) -> Result<(u16, u16), ClientError> {
        Ok((cols, rows))
    }
    fn attach(&self, id: &str, _cols: u16, _rows: u16) -> Attaching {
        let id = id.to_string();
        Box::pin(async move { Err(ClientError::NotRunning(id)) })
    }
}

#[test]
fn a_database_at_another_schema_keeps_its_chat_and_session_rows_when_the_provider_changes() {
    let dir = std::env::temp_dir().join(format!("prw-devchat-schema-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let state_dir = StateDir::new(&dir);
    let mut conn = store::open(&state_dir.db()).unwrap();
    let chat = Chat::open_record(&mut conn, &json!({"name": "x"}), 1).unwrap();
    let sid: SessionId = "chat-1".parse().unwrap();
    let mut record = Record::new(sid.clone());
    record.state = "running".into();
    record.cli = Cli::Claude;
    Record::claim(&mut conn, &record, false).unwrap();
    Chat::set(&mut conn, &chat.id, Some("chat-1"), "running", "").unwrap();
    conn.execute_batch(&format!("PRAGMA user_version = {}", SCHEMA - 2))
        .unwrap();

    let before = Record::get(&conn, &sid).unwrap().unwrap().state;

    DevChat::prepare_provider(
        &state_dir,
        &Idle,
        &mut conn,
        Some(&chat.id),
        ChatProvider::Agy,
        true,
        true,
    );

    assert_eq!(Chat::get(&conn, &chat.id).unwrap().state, "running");
    assert_eq!(Record::get(&conn, &sid).unwrap().unwrap().state, before);
    assert_ne!(before, "ended");
    let _ = fs::remove_dir_all(&dir);
}
