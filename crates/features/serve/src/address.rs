use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use tokio::net::TcpListener;

pub struct Address<'a>(&'a mut Connection);

const WAIT_SECS: u64 = 10;

fn wait() -> Duration {
    let secs = std::env::var("PRW_PORT_WAIT_SECS")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs(secs.unwrap_or(WAIT_SECS))
}

impl<'a> Address<'a> {
    pub fn of(conn: &'a mut Connection) -> Self {
        Self(conn)
    }

    pub fn token(&mut self) -> Result<String, Failure> {
        if let Some(token) = keep::Keep::on(self.0)
            .serve_get("token")?
            .filter(|token| token.len() == 64)
        {
            return Ok(token);
        }
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|why| usage(format!("no random token: {why}")))?;
        let token: String = bytes.iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        });
        keep::Keep::on(self.0).serve_put("token", &token)?;
        Ok(token)
    }

    #[allow(clippy::disallowed_methods)]
    pub async fn bind(&mut self) -> Result<TcpListener, Failure> {
        let saved: Option<u16> = keep::Keep::on(self.0)
            .serve_get("port")?
            .and_then(|port| port.parse().ok());
        let ends = Instant::now() + wait();
        loop {
            match TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], saved.unwrap_or(0)))).await {
                Ok(listener) => {
                    let port = listener
                        .local_addr()
                        .map_err(|why| usage(why.to_string()))?
                        .port();
                    keep::Keep::on(self.0).serve_put("port", &port.to_string())?;
                    return Ok(listener);
                }
                Err(why) if Instant::now() >= ends => {
                    let port = saved.unwrap_or(0);
                    return Err(usage(format!(
                        "port {port} is still taken after {} s ({why}): close what uses it, then start prw serve again",
                        wait().as_secs()
                    )));
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(250)).await,
            }
        }
    }
}
