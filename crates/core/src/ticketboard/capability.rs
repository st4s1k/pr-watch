use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    LogWork,
    Attachment,
    Changelog,
    Schema,
    Confluence,
    Unflag,
}

impl fmt::Display for Capability {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Capability::LogWork => "log work",
            Capability::Attachment => "download an attachment",
            Capability::Changelog => "read a ticket's changelog",
            Capability::Schema => "read its ticket types and fields",
            Capability::Confluence => "read a Confluence page",
            Capability::Unflag => "clear a ticket's Flagged mark",
        })
    }
}
