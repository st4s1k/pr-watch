pub(super) struct ReleaseList;

impl ReleaseList {
    pub(super) fn path(repo: &str) -> String {
        format!("repos/{repo}/releases?per_page=30")
    }

    pub(super) fn split(out: &str) -> (Option<String>, &str) {
        if !out.starts_with("HTTP/") {
            return (None, out);
        }
        let (head, body) = out
            .split_once("\r\n\r\n")
            .or_else(|| out.split_once("\n\n"))
            .unwrap_or((out, ""));
        let etag = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("etag")
                .then(|| value.trim().to_string())
        });
        (etag, body)
    }
}
