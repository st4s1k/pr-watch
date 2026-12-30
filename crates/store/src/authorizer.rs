use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::Connection;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    App,
    PrWatch,
    TicketWorkflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableClass {
    Delivery,
    Shared,
    Asks,
}

pub const TABLE_CLASSES: &[(&str, TableClass)] = &[
    ("states", TableClass::Shared),
    ("moves", TableClass::Shared),
    ("pictures", TableClass::Shared),
    ("items", TableClass::Shared),
    ("names", TableClass::Shared),
    ("dones", TableClass::Shared),
    ("changes", TableClass::Shared),
    ("serve", TableClass::Shared),
    ("sessions", TableClass::Shared),
    ("staged", TableClass::Delivery),
    ("replies", TableClass::Delivery),
    ("switches", TableClass::Shared),
    ("errors", TableClass::Shared),
    ("error_history", TableClass::Shared),
    ("chats", TableClass::Delivery),
    ("chat_messages", TableClass::Delivery),
    ("chat_asks", TableClass::Delivery),
    ("drafts", TableClass::Delivery),
    ("ticket_asks", TableClass::Delivery),
    ("memory", TableClass::Shared),
    ("pr_links", TableClass::Delivery),
    ("asks", TableClass::Asks),
    ("ask_answers", TableClass::Asks),
    ("slack_messages", TableClass::Shared),
    ("slack_cursors", TableClass::Shared),
    ("slack_links", TableClass::Shared),
];

const ALLOWED_READ_PRAGMAS: &[&str] = &[
    "data_version",
    "user_version",
    "journal_mode",
    "synchronous",
    "foreign_keys",
    "trusted_schema",
    "cell_size_check",
    "query_only",
    "busy_timeout",
    "table_info",
    "table_list",
    "index_list",
    "quick_check",
];

pub struct Authorizer;

impl Authorizer {
    pub fn class_of_with(classes: &[(&str, TableClass)], table: &str) -> Option<TableClass> {
        classes
            .iter()
            .find(|(name, _)| *name == table)
            .map(|(_, class)| *class)
    }

    pub fn may_write(role: Role, class: TableClass) -> bool {
        match role {
            Role::App => true,
            Role::PrWatch => matches!(class, TableClass::Shared | TableClass::Asks),
            Role::TicketWorkflow => matches!(
                class,
                TableClass::Delivery | TableClass::Shared | TableClass::Asks
            ),
        }
    }

    pub(crate) fn install(conn: &mut Connection, role: Role) {
        Self::install_with(conn, role, TABLE_CLASSES);
    }

    pub(crate) fn install_with(
        conn: &mut Connection,
        role: Role,
        classes: &'static [(&'static str, TableClass)],
    ) {
        if let Err(why) = conn.authorizer(Some(move |ctx: AuthContext<'_>| {
            Self::authorize(role, classes, ctx.action)
        })) {
            tracing::warn!(?role, %why, "could not install sqlite authorizer");
        }
    }

    fn authorize(
        role: Role,
        classes: &[(&str, TableClass)],
        action: AuthAction<'_>,
    ) -> Authorization {
        match action {
            AuthAction::Select
            | AuthAction::Read { .. }
            | AuthAction::Transaction { .. }
            | AuthAction::Savepoint { .. }
            | AuthAction::Function { .. }
            | AuthAction::Recursive => Authorization::Allow,
            AuthAction::Pragma {
                pragma_name,
                pragma_value,
            } => {
                if pragma_value.is_none()
                    && ALLOWED_READ_PRAGMAS
                        .iter()
                        .any(|allowed| pragma_name.eq_ignore_ascii_case(allowed))
                {
                    Authorization::Allow
                } else {
                    Authorization::Deny
                }
            }
            AuthAction::Insert { table_name }
            | AuthAction::Update { table_name, .. }
            | AuthAction::Delete { table_name } => match Self::class_of_with(classes, table_name) {
                Some(class) if Self::may_write(role, class) => Authorization::Allow,
                Some(_) | None => Authorization::Deny,
            },
            _ => Authorization::Deny,
        }
    }
}

#[cfg(test)]
#[path = "tests/authorizer.rs"]
mod tests;
