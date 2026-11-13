//! The write that changes a PR's title, description or base: one `gh pr edit` with only the flags named.

/// What to change: each part is changed when named.
#[derive(Default)]
pub struct Edit<'a> {
    pub title: Option<&'a str>,
    /// A file with the new description.
    pub body_file: Option<&'a str>,
    pub base: Option<&'a str>,
}
