//! Who may ask: the Host (this computer; on the phone's listener its network address), the client (a device of that
//! network), the addresses only the computer itself may use, the page's own Origin on a POST, then the token.
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::app::App;

const LOCAL_HOSTS: [&str; 2] = ["127.0.0.1", "localhost"];
/// Never from the phone: the setup, the update, Undo, the terminal, the app's window request, the window's keys, the Welcome tab's rows (they name
/// the host and what is installed), a merged branch's deletion, and what Settings changes on this computer outside
/// config.json (Uninstall, Jira's login and test, Claude Code's switches, rules and instructions, a skill's file shown). A
/// Settings save of a risky key is in rust-settings (it checks `RISKY` there).
const LOCAL_ONLY: [&str; 13] = [
    "/api/setup/",
    "/api/update",
    "/api/terminal/",
    "/api/config/rollback",
    "/api/config/undo",
    "/api/app/ui-kit",
    "/api/quit",
    "/api/keys",
    "/api/welcome",
    "/api/repos/",
    "/api/settings",
    "/api/settings/",
    "/api/merged/branch",
];
const POLICY: &str = "default-src 'none'; frame-ancestors 'none'";

/// The check of who may ask.
pub struct Guard;

impl Guard {
    /// The host of a Host header or an Origin's netloc: no port, no brackets, lower case.
    pub fn host_name(netloc: &str) -> String {
        let netloc = netloc.trim().to_ascii_lowercase();
        if let Some(inner) = netloc.strip_prefix('[') {
            return inner.split(']').next().unwrap_or("").to_string();
        }
        match netloc.matches(':').count() {
            1 => netloc.split(':').next().unwrap_or("").to_string(),
            _ => netloc,
        }
    }

    fn refuse(path: &str, text: &str) -> Response {
        if path.starts_with("/api/") {
            let body = serde_json::json!({"error": "forbidden", "message": text});
            return (StatusCode::FORBIDDEN, axum::Json(body)).into_response();
        }
        let page = format!(
        "<!doctype html><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\">\
         <title>PR Watch</title><p style=\"font:16px -apple-system,sans-serif;margin:24px\">{text}</p>"
    );
        (
            StatusCode::FORBIDDEN,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
            page,
        )
            .into_response()
    }

    fn query_token(query: Option<&str>) -> &str {
        query
            .into_iter()
            .flat_map(|query| query.split('&'))
            .find_map(|pair| pair.strip_prefix("t="))
            .unwrap_or("")
    }

    fn same(one: &str, other: &str) -> bool {
        one.len() == other.len()
            && one
                .bytes()
                .zip(other.bytes())
                .fold(0, |acc, (a, b)| acc | (a ^ b))
                == 0
    }

    /// A POST comes from PR Watch itself: its Origin is this address (the Host).
    fn own_origin(headers: &HeaderMap, host: &str) -> bool {
        let origin = headers
            .get(header::ORIGIN)
            .and_then(|origin| origin.to_str().ok())
            .unwrap_or("");
        origin
            .strip_prefix("http://")
            .is_some_and(|netloc| netloc.eq_ignore_ascii_case(host.trim()))
    }

    pub async fn check(
        State(app): State<App>,
        ConnectInfo(peer): ConnectInfo<SocketAddr>,
        request: Request,
        next: Next,
    ) -> Response {
        let path = request.uri().path().to_string();
        let host_header = request
            .headers()
            .get(header::HOST)
            .and_then(|host| host.to_str().ok())
            .unwrap_or("")
            .to_string();
        let name = Self::host_name(&host_header);
        if app.lan {
            if !app.shared.phone.client_ok(peer.ip()) {
                return Self::refuse(
                    &path,
                    "This PR Watch answers only devices on its own network.",
                );
            }
            if !app.shared.phone.host_ok(&name) {
                return Self::refuse(&path, "This address does not open PR Watch.");
            }
            if LOCAL_ONLY
                .iter()
                .any(|only| path == *only || (only.ends_with('/') && path.starts_with(only)))
            {
                return Self::refuse(&path, "This opens only on the computer itself.");
            }
        } else if !LOCAL_HOSTS.contains(&name.as_str()) {
            return Self::refuse(&path, "This address does not open PR Watch.");
        }
        if request.method() == Method::POST && !Self::own_origin(request.headers(), &host_header) {
            return Self::refuse(&path, "This opens only from PR Watch's own page.");
        }
        let given = Self::query_token(request.uri().query()).to_string();
        if !Self::same(&given, &app.shared.token) {
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({"error": "forbidden"})),
            )
                .into_response();
        }
        let mut response = next.run(request).await;
        let headers = response.headers_mut();
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        headers.insert(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        );
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(POLICY),
        );
        response
    }
}
