pub(crate) struct NoteEdit {
    pub path: String,
    pub fresh: bool,
}

impl NoteEdit {
    pub fn of_status(line: &str) -> Option<NoteEdit> {
        Some(NoteEdit {
            path: line.get(3..).filter(|path| !path.is_empty())?.to_string(),
            fresh: line.starts_with("??"),
        })
    }
}
