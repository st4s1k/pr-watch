/// One of the clone's edited or new files, its path from the repo's root
pub(crate) struct NoteEdit {
    pub path: String,
    pub fresh: bool,
}

impl NoteEdit {
    /// The file a `git status --porcelain` line names; none for a line with no path
    pub fn of_status(line: &str) -> Option<NoteEdit> {
        Some(NoteEdit {
            path: line.get(3..).filter(|path| !path.is_empty())?.to_string(),
            fresh: line.starts_with("??"),
        })
    }
}
