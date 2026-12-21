crate::textid::text_id!(TicketKey, BadTicketKey, "is not a ticket key (PROJECT-123)");

impl TicketKey {
    pub fn project(&self) -> &str {
        self.0.split_once('-').map_or("", |(project, _)| project)
    }

    fn valid(text: &str) -> bool {
        let Some((project, digits)) = text.split_once('-') else {
            return false;
        };
        let mut chars = project.bytes();
        let Some(first) = chars.next() else {
            return false;
        };
        first.is_ascii_uppercase()
            && chars.all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            && !digits.is_empty()
            && digits.bytes().all(|b| b.is_ascii_digit())
    }

    pub fn parse_unit(
        text: &str,
    ) -> Result<(TicketKey, Option<crate::reponame::RepoName>), BadTicketKey> {
        match text.split_once('@') {
            Some((key, repo)) => match (key.parse(), repo.parse::<crate::reponame::RepoName>()) {
                (Ok(key), Ok(repo)) => Ok((key, Some(repo))),
                _ => Err(BadTicketKey(text.to_string())),
            },
            None => Ok((text.parse()?, None)),
        }
    }
}

#[cfg(test)]
#[path = "tests/ticketkey.rs"]
mod tests;
