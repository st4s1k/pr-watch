#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostCommand<'a> {
    pub session: Option<&'a str>,
    pub state_dir: Option<&'a str>,
}

impl<'a> HostCommand<'a> {
    const PROGRAM: &'static str = "pr-watch-session";
    const FOLDER: &'static str = " --state-dir ";

    pub fn read(command: &'a str) -> Option<Self> {
        let own = Self::after_program(command, Self::PROGRAM)?;
        let own = own.split_once(" -- ").map_or(own, |(own, _)| own);
        let session = own
            .split_whitespace()
            .next()
            .filter(|word| !word.starts_with("--"));
        let state_dir = own
            .split_once(Self::FOLDER)
            .map(|(_, rest)| rest.split_once(" --").map_or(rest, |(folder, _)| folder))
            .map(|folder| folder.trim().trim_matches(['"', '\'']))
            .filter(|folder| !folder.is_empty());
        Some(Self { session, state_dir })
    }

    pub fn after_program(command: &'a str, name: &str) -> Option<&'a str> {
        let trimmed = command.trim_start();
        if let Some(quote) = trimmed.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let (program, rest) = trimmed[quote.len_utf8()..].split_once(quote)?;
            let is_whole_name = rest.is_empty() || rest.starts_with(char::is_whitespace);
            return (is_whole_name && Self::program_name_is(program, name)).then_some(rest);
        }
        let lower = trimmed.to_ascii_lowercase();
        let needle = name.to_ascii_lowercase();
        for (at, _) in lower.match_indices(&needle) {
            let (folder, rest) = (&trimmed[..at], &trimmed[at + needle.len()..]);
            let after_exe = if rest
                .get(..4)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(".exe"))
            {
                &rest[4..]
            } else {
                rest
            };
            let is_whole_name = after_exe.is_empty() || after_exe.starts_with(char::is_whitespace);
            if is_whole_name && Self::is_program_folder(folder) {
                return Some(after_exe);
            }
        }
        None
    }

    pub fn is_program_folder(folder: &str) -> bool {
        if folder.is_empty() {
            return true;
        }
        if !folder.ends_with(['/', '\\']) {
            return false;
        }
        if !folder.contains(char::is_whitespace) {
            return true;
        }
        if folder.contains(" /")
            || folder.contains(" \\")
            || folder.contains(" ./")
            || folder.contains(" ../")
            || folder.contains(" .\\")
            || folder.contains(" ..\\")
            || folder.contains(" ~/")
        {
            return false;
        }
        let bytes = folder.as_bytes();
        folder.starts_with(['/', '\\', '~'])
            || folder.starts_with("./")
            || folder.starts_with("../")
            || folder.starts_with(".\\")
            || folder.starts_with("..\\")
            || (bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && matches!(bytes[2], b'/' | b'\\'))
    }

    fn program_name_is(program: &str, name: &str) -> bool {
        let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
        let stem = match file.len().checked_sub(".exe".len()) {
            Some(at)
                if file
                    .get(at..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(".exe")) =>
            {
                &file[..at]
            }
            _ => file,
        };
        stem.eq_ignore_ascii_case(name)
    }
}

#[cfg(test)]
#[path = "tests/hostcommand.rs"]
mod tests;
