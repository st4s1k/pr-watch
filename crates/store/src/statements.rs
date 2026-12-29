use rusqlite::Connection;

pub(crate) struct Statements;

impl Statements {
    #[cfg(any(test, feature = "mocks"))]
    pub(crate) fn counted(conn: &mut Connection) {
        if let Err(why) = conn.trace_v2(
            rusqlite::trace::TraceEventCodes::SQLITE_TRACE_STMT,
            Some(|_: rusqlite::trace::TraceEvent<'_>| {
                prw_types::loads::Loads::note(prw_types::loads::Load::Statements);
            }),
        ) {
            tracing::warn!(%why, "could not install sqlite statement tracer");
        }
    }

    #[cfg(not(any(test, feature = "mocks")))]
    pub(crate) fn counted(_: &mut Connection) {}
}
