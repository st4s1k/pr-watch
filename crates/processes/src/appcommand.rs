use std::path::Path;

pub(crate) struct AppCommand;

impl AppCommand {
    const WINDOW: &'static str = "window";

    pub(crate) fn starts(command: &str, program: &Path) -> bool {
        let program = program.to_string_lossy();
        let program = program.split_whitespace().collect::<Vec<_>>().join(" ");
        let Some(rest) = command.strip_prefix(&program) else {
            return false;
        };
        if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
            return false;
        }
        let mut words = rest.split_whitespace().peekable();
        words.next_if_eq(&Self::WINDOW);
        words.next().is_none_or(|word| word.starts_with('-'))
    }
}

#[cfg(test)]
#[path = "tests/appcommand.rs"]
mod tests;
