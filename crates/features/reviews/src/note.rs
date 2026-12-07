use prw_store::keep;
use prw_store::store::Connection;
use prw_types::failure::{usage, Failure};
use serde::{Deserialize, Serialize};

pub(crate) struct Note;

impl Note {
    pub(crate) fn read<T: for<'a> Deserialize<'a>>(
        conn: &Connection,
        kind: &str,
        key: &str,
    ) -> Result<Option<T>, Failure> {
        keep::Keep::on(conn)
            .note_get(kind, key)?
            .map(|text| {
                serde_json::from_str(&text).map_err(|why| usage(format!("{kind} of {key}: {why}")))
            })
            .transpose()
    }

    pub(crate) fn write<T: Serialize>(
        conn: &mut Connection,
        kind: &str,
        key: &str,
        value: &T,
    ) -> Result<(), Failure> {
        let text = serde_json::to_string(value).map_err(|why| usage(format!("{kind}: {why}")))?;
        keep::Keep::on(conn).note_put(kind, key, &text)
    }
}
