//! Reading Settings' pages: the names a section lists, and whether its Advanced fold is open.
#![allow(dead_code)]

/// The names a section shows before its Advanced fold, and those inside it, as typed (an apostrophe unescaped; a line that waits for Jira is not one).
pub fn names(html: &str) -> (Vec<String>, Vec<String>) {
    let items = |part: &str| -> Vec<String> {
        part.split("<div class=\"field")
            .skip(1)
            .filter(|field| !field.starts_with(" jira-line"))
            .filter_map(|field| field.split("data-name=\"").nth(1))
            .map(|name| name.split('"').next().unwrap().replace("&#x27;", "'"))
            .collect()
    };
    match html.split_once("<details class=\"advanced\"") {
        Some((first, fold)) => (items(first), items(fold)),
        None => (items(html), vec![]),
    }
}

pub fn is_open(html: &str) -> bool {
    html.split_once("<details class=\"advanced\"")
        .is_some_and(|(_, fold)| fold.split('>').next().unwrap().contains(" open"))
}

/// A page of the server with its token.
pub fn page(server: &super::server::Server, path: &str) -> super::server::Reply {
    server.get(&format!(
        "{path}{}t={}",
        super::server::join(path),
        server.token
    ))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A post as htmx sends a form: from the page's own origin, with the fields as pairs in order.
pub fn post(
    server: &super::server::Server,
    path: &str,
    fields: &[(&str, &str)],
) -> super::server::Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let path = format!("{path}?t={}", server.token);
    let body: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect();
    let form = ("Content-Type", "application/x-www-form-urlencoded");
    let headers = [("Origin", origin.as_str()), ("HX-Request", "true"), form];
    server.ask("POST", &path, &headers, &body.join("&"))
}
