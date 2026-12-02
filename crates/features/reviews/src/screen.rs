use prw_core::sessions::Sessions;

pub(crate) struct Screen<'a> {
    sessions: &'a dyn Sessions,
}

impl<'a> Screen<'a> {
    pub(crate) fn of(sessions: &'a dyn Sessions) -> Self {
        Self { sessions }
    }

    pub(crate) fn lines(&self, id: &str) -> Vec<String> {
        let screen = self.sessions.screen(id).unwrap_or_default();
        screen["lines"]
            .as_array()
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(|line| line.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "tests/screen.rs"]
mod tests;
