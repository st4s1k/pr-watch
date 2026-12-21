use notify::Event;

pub struct FileChange;

impl FileChange {
    pub fn of(event: &notify::Result<Event>) -> Option<&Event> {
        event.as_ref().ok().filter(|e| !e.kind.is_access())
    }
}

#[cfg(test)]
#[path = "tests/filechange.rs"]
mod tests;
