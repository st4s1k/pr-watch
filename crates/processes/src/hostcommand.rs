#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostCommand<'a> {
    pub session: Option<&'a str>,
    pub state_dir: Option<&'a str>,
}

impl<'a> HostCommand<'a> {
    const PROGRAM: &'static str = "pr-watch-session";
    const FOLDER: &'static str = " --state-dir ";

    pub fn read(command: &'a str) -> Option<Self> {
        let own = Self::after_program(command)?;
        let own = own.split_once(" -- ").map_or(own, |(own, _)| own);
        let session = own
            .split_whitespace()
            .next()
            .filter(|word| !word.starts_with("--"));
        let state_dir = own
            .split_once(Self::FOLDER)
            .map(|(_, rest)| rest.split_once(" --").map_or(rest, |(folder, _)| folder))
            .map(|folder| folder.trim().trim_matches('"'))
            .filter(|folder| !folder.is_empty());
        Some(Self { session, state_dir })
    }

    fn after_program(command: &str) -> Option<&str> {
        let at = command.find(Self::PROGRAM)?;
        let (folder, rest) = (&command[..at], &command[at + Self::PROGRAM.len()..]);
        let rest = rest.strip_prefix(".exe").unwrap_or(rest);
        let is_whole_name = rest.is_empty() || rest.starts_with(char::is_whitespace);
        (is_whole_name && Self::is_folder(folder)).then_some(rest)
    }

    fn is_folder(text: &str) -> bool {
        text.is_empty()
            || (text.ends_with(['/', '\\']) && !text.contains(" /") && !text.contains(" -"))
    }
}

#[cfg(test)]
#[path = "tests/hostcommand.rs"]
mod tests;
