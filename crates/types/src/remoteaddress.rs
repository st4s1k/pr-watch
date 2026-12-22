pub struct RemoteAddress;

impl RemoteAddress {
    pub fn place(url: &str) -> Option<(String, String)> {
        let (authority, tail) = match url.split_once("://") {
            Some((_, after)) => after.split_once('/')?,
            None => url
                .split_once(':')
                .filter(|(_, tail)| !tail.starts_with('/'))?,
        };
        let host = authority.rsplit('@').next()?.split(':').next()?;
        let repo = tail.trim_matches('/').trim_end_matches(".git");
        (!host.is_empty() && repo.matches('/').count() == 1)
            .then(|| (host.to_string(), repo.to_string()))
    }
}

#[cfg(test)]
#[path = "tests/remoteaddress.rs"]
mod tests;
