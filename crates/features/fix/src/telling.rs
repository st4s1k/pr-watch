use prw_store::store::Db;

use crate::press::Said;
use crate::tell::Tell;

pub(crate) struct Telling {
    pub session: String,
    pub name: String,
    pub key: String,
    pub toast: String,
    pub stop: bool,
}

impl Telling {
    pub fn keep(self, conn: &mut Db) -> Said {
        let Self {
            session,
            name,
            key,
            toast,
            stop,
        } = self;
        let tell = Tell::of(&session, &key);
        match tell.is_yours_to_change(conn) {
            Ok(true) => {}
            Ok(false) => return (false, format!("{toast}: {session} does not hold this PR")),
            Err(why) => {
                return (
                    false,
                    format!("{toast}: its session could not be read: {why}"),
                )
            }
        }
        let done = if stop {
            tell.stop(conn)
        } else {
            tell.again(conn)
        };
        match done {
            Ok(()) if stop => (
                true,
                format!("{toast}: stopped telling {name}: nothing more about this PR goes to it"),
            ),
            Ok(()) => (
                true,
                format!("{toast}: telling {name} again: the open findings go first"),
            ),
            Err(why) => (false, format!("{toast}: not kept: {}", why.line)),
        }
    }
}
