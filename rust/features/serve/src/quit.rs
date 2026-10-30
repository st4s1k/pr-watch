//! `prw quit`: asks the running prw serve to stop (its own address, from the db) and waits until its port is free.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::Path;
use std::time::{Duration, Instant};

use prw_core::wire::{usage, Reply};
use prw_core::{keep, paths, store};

pub fn run(state_dir: &Path) -> Reply {
    let conn = store::open(&paths::db(state_dir)).map_err(usage)?;
    let (port, token) = (
        keep::serve_get(&conn, "port")?.and_then(|port| port.parse::<u16>().ok()),
        keep::serve_get(&conn, "token")?,
    );
    let (Some(port), Some(token)) = (port, token) else {
        return Ok("prw serve is not running\n".into());
    };
    let to = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = TcpStream::connect_timeout(&to, Duration::from_secs(2)) else {
        return Ok("prw serve is not running\n".into());
    };
    let text = format!(
        "POST /api/quit?t={token} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: http://127.0.0.1:{port}\r\n\
         Content-Length: 0\r\nConnection: close\r\n\r\n"
    );
    stream
        .write_all(text.as_bytes())
        .map_err(|why| usage(why.to_string()))?;
    let _ = stream.read_to_end(&mut Vec::new());
    let ends = Instant::now() + Duration::from_secs(10);
    while Instant::now() < ends {
        if TcpStream::connect_timeout(&to, Duration::from_millis(200)).is_err() {
            return Ok("prw serve stopped\n".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(usage(format!(
        "prw serve on port {port} did not stop within 10 s"
    )))
}
