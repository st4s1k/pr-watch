//! A running prw serve: its address and token, as the db keeps them, and the requests the words make to it as the
//! page does.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use prw_core::statedir::StateDir;
use prw_core::wire::{usage, Failure};
use prw_core::{keep, store};

pub struct Running {
    pub port: u16,
    pub to: SocketAddr,
    token: String,
}

impl Running {
    /// The serve of this folder when its port answers; none when the db holds no address or nobody listens.
    pub fn find(state_dir: &StateDir) -> Result<Option<Running>, Failure> {
        let conn = store::open(&state_dir.db()).map_err(usage)?;
        let (port, token) = (
            keep::Keep::on(&conn)
                .serve_get("port")?
                .and_then(|port| port.parse::<u16>().ok()),
            keep::Keep::on(&conn).serve_get("token")?,
        );
        let (Some(port), Some(token)) = (port, token) else {
            return Ok(None);
        };
        let to = SocketAddr::from(([127, 0, 0, 1], port));
        Ok(TcpStream::connect_timeout(&to, Duration::from_secs(2))
            .is_ok()
            .then_some(Running { port, to, token }))
    }

    /// A POST with a JSON body, as the page makes it; its answer's body.
    pub fn post(&self, path: &str, body: &str) -> Result<String, Failure> {
        self.request("POST", path, body).map(|(_, body)| body)
    }

    /// The address of `path` with the token.
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}?t={}", self.port, self.token)
    }

    /// A GET that stays open, as the app holds its stream (`/api/stream?app=1`): what comes is read and dropped until serve
    /// ends it, or says nothing for `quiet` (the stream's comment line comes every 15 s, so a silence is a serve that is gone).
    pub fn hold(&self, path: &str, quiet: Duration) -> Result<(), Failure> {
        let mut stream = TcpStream::connect_timeout(&self.to, Duration::from_secs(2))
            .map_err(|why| usage(why.to_string()))?;
        stream
            .set_read_timeout(Some(quiet))
            .map_err(|why| usage(why.to_string()))?;
        let (port, token) = (self.port, &self.token);
        let join = if path.contains('?') { '&' } else { '?' };
        let text = format!(
            "GET {path}{join}t={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
             Accept: text/event-stream\r\n\r\n"
        );
        stream
            .write_all(text.as_bytes())
            .map_err(|why| usage(why.to_string()))?;
        let mut sink = [0u8; 1024];
        while matches!(stream.read(&mut sink), Ok(read) if read > 0) {}
        Ok(())
    }

    /// One request, as the page makes it: (the status, the body).
    pub fn request(&self, method: &str, path: &str, body: &str) -> Result<(u16, String), Failure> {
        let mut stream = TcpStream::connect_timeout(&self.to, Duration::from_secs(2))
            .map_err(|why| usage(why.to_string()))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(660)))
            .map_err(|why| usage(why.to_string()))?;
        let (port, token) = (self.port, &self.token);
        let join = if path.contains('?') { '&' } else { '?' };
        let text = format!(
            "{method} {path}{join}t={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream
            .write_all(text.as_bytes())
            .map_err(|why| usage(why.to_string()))?;
        let mut raw = String::new();
        let _ = stream.read_to_string(&mut raw);
        let (head, body) = raw.split_once("\r\n\r\n").unwrap_or(("", ""));
        let status = head
            .split_whitespace()
            .nth(1)
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        Ok((status, body.to_string()))
    }
}

#[cfg(test)]
#[path = "tests/running.rs"]
mod tests;
