use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use prw_core::log::{self, Logs};
use prw_store::keep;
use serde_json::{json, Value};
use tokio::net::TcpListener;
use tokio::sync::watch;

use crate::app::{App, Shared};

const PRIVATE: [&str; 6] = [
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "169.254.0.0/16",
    "fc00::/7",
    "fe80::/10",
];
const EVERY_SECS: f64 = 15.0;

#[derive(Clone, Default)]
pub struct Network {
    pub ip: String,
    pub cidr: String,
    pub kind: String,
    pub local_name: String,
}

impl Network {
    fn label(&self) -> String {
        let kind = if self.kind.is_empty() {
            "network"
        } else {
            &self.kind
        };
        format!("{kind} {}", self.cidr).trim().to_string()
    }
}

#[derive(Default)]
struct Inner {
    status: String,
    network: Network,
    port: u16,
    stop: Option<watch::Sender<bool>>,
    at: Option<SocketAddr>,
}

#[derive(Default)]
pub struct Phone {
    inner: Mutex<Inner>,
    turn: tokio::sync::Mutex<()>,
}

pub fn local_network() -> Option<Network> {
    if let Some(file) = std::env::var_os("PRW_NETWORK") {
        let found: Value = std::fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())?;
        let text = |key: &str| found[key].as_str().unwrap_or("").to_string();
        return Some(Network {
            ip: text("ip"),
            cidr: text("cidr"),
            kind: text("kind"),
            local_name: text("local_name"),
        })
        .filter(|network| !network.ip.is_empty());
    }
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let IpAddr::V4(ip) = socket.local_addr().ok()?.ip() else {
        return None;
    };
    let [a, b, c, _] = ip.octets();
    if ip.is_loopback() || ip.is_unspecified() {
        return None;
    }
    Some(Network {
        ip: ip.to_string(),
        cidr: format!("{a}.{b}.{c}.0/24"),
        kind: String::new(),
        local_name: String::new(),
    })
}

fn inside(ip: IpAddr, cidr: &str) -> bool {
    let Some((base, bits)) = cidr.split_once('/') else {
        return false;
    };
    let (Ok(base), Ok(bits)) = (base.parse::<IpAddr>(), bits.parse::<u32>()) else {
        return false;
    };
    let same = |a: &[u8], b: &[u8]| {
        let (whole, rest) = ((bits / 8) as usize, bits % 8);
        a.len() == b.len()
            && whole <= a.len()
            && a[..whole] == b[..whole]
            && (rest == 0 || whole >= a.len() || (a[whole] ^ b[whole]) >> (8 - rest) == 0)
    };
    match (ip, base) {
        (IpAddr::V4(a), IpAddr::V4(b)) => bits <= 32 && same(&a.octets(), &b.octets()),
        (IpAddr::V6(a), IpAddr::V6(b)) => bits <= 128 && same(&a.octets(), &b.octets()),
        _ => false,
    }
}

fn plain(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
        IpAddr::V4(_) => ip,
    }
}

fn url(network: &Network, port: u16, token: &str) -> String {
    let host = if network.ip.contains(':') {
        format!("[{}]", network.ip)
    } else {
        network.ip.clone()
    };
    format!("http://{host}:{port}/?t={token}")
}

fn every() -> Duration {
    let secs = std::env::var("PRW_PHONE_EVERY")
        .ok()
        .and_then(|secs| secs.parse().ok());
    Duration::from_secs_f64(secs.unwrap_or(EVERY_SECS))
}

impl Phone {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub fn client_ok(&self, ip: IpAddr) -> bool {
        let ip = plain(ip);
        if let Ok(extra) = std::env::var("PRW_PHONE_CLIENTS") {
            if inside(ip, &extra) {
                return true;
            }
        }
        if !PRIVATE.iter().any(|range| inside(ip, range)) {
            return false;
        }
        let cidr = self.inner().network.cidr.clone();
        cidr.is_empty()
            || matches!(ip, IpAddr::V6(v6) if v6.segments()[0] & 0xffc0 == 0xfe80)
            || inside(ip, &cidr)
    }

    pub fn host_ok(&self, name: &str) -> bool {
        let inner = self.inner();
        inner.at.is_some()
            && (name == inner.network.ip.to_ascii_lowercase()
                || (!inner.network.local_name.is_empty()
                    && name == inner.network.local_name.to_ascii_lowercase()))
    }

    pub async fn reconcile(&self, shared: &Arc<Shared>, build: fn(App) -> Router) -> String {
        let _turn = self.turn.lock().await;
        let on = shared
            .with_db(|db| keep::Keep::on(db).serve_get("phone"))
            .ok()
            .flatten()
            .as_deref()
            == Some("on");
        let port = shared
            .with_db(|db| keep::Keep::on(db).serve_get("port"))
            .ok()
            .flatten()
            .and_then(|p| p.parse().ok());
        let network = if on { local_network() } else { None };
        let remembered = shared
            .with_db(|db| keep::Keep::on(db).serve_get("phone_network"))
            .ok()
            .flatten();
        if let (true, Some(network), None) = (on, &network, &remembered) {
            let _ =
                shared.with_db(|db| keep::Keep::on(db).serve_put("phone_network", &network.cidr));
        }
        let status = match (&network, remembered, on) {
            (_, _, false) => "off",
            (None, _, true) => "no-network",
            (Some(network), Some(wanted), true) if wanted != network.cidr => "other-network",
            _ => "listening",
        };
        let at = network
            .as_ref()
            .filter(|_| status == "listening")
            .and_then(|network| Some(SocketAddr::new(network.ip.parse().ok()?, port?)));
        {
            let mut inner = self.inner();
            if inner.at.is_some() && inner.at != at {
                close(&mut inner);
            }
            inner.network = network.clone().unwrap_or_default();
            inner.port = port.unwrap_or(0);
        }
        let mut status = status.to_string();
        let closed = self.inner().at.is_none();
        if let (Some(at), true) = (at, closed) {
            match TcpListener::bind(at).await {
                Ok(listener) => self.open(shared, build, listener, at),
                Err(_) => status = "port-taken".into(),
            }
        }
        self.inner().status.clone_from(&status);
        status
    }

    fn open(
        &self,
        shared: &Arc<Shared>,
        build: fn(App) -> Router,
        listener: TcpListener,
        at: SocketAddr,
    ) {
        let (stop, ended) = watch::channel(false);
        let app = App {
            shared: Arc::clone(shared),
            lan: true,
            stop: ended.clone(),
        };
        let service = build(app).into_make_service_with_connect_info::<SocketAddr>();
        let mut over = ended;
        tokio::spawn(async move {
            let _ = axum::serve(listener, service)
                .with_graceful_shutdown(async move {
                    let _ = over.changed().await;
                })
                .await;
        });
        let mut inner = self.inner();
        inner.stop = Some(stop);
        inner.at = Some(at);
    }

    pub fn stop(&self) {
        close(&mut self.inner());
    }

    pub fn answer(&self, shared: &Shared) -> Value {
        let on = shared
            .with_db(|db| keep::Keep::on(db).serve_get("phone"))
            .ok()
            .flatten()
            .as_deref()
            == Some("on");
        let inner = self.inner();
        let status = if on { inner.status.as_str() } else { "off" };
        let mut lines = Vec::new();
        let mut say = |text: String, level: &str| lines.push(json!({"text": text, "level": level}));
        let label = if inner.network.ip.is_empty() {
            String::new()
        } else {
            inner.network.label()
        };
        let mut address = String::new();
        match status {
            "listening" => {
                address = url(&inner.network, inner.port, &shared.token);
                say(format!("Listening on {label}."), "info");
            }
            "no-network" => say("This Mac has no Wi-Fi or network address right now. It listens again once it has one.".into(), "warn"),
            "other-network" => say("Paused, because this Mac is on another network. It listens again on the network where you turned it on. To use this network, switch it off and on.".into(), "warn"),
            "port-taken" => say(format!("Another app uses port {} on {}. Close that app. PR Watch tries again every few seconds.", inner.port, inner.network.ip), "bad"),
            _ => {}
        }
        let qr = if address.is_empty() {
            String::new()
        } else {
            qr(&address)
        };
        json!({"on": on, "status": status, "url": address, "network": label, "lines": lines, "qr": qr})
    }

    pub async fn switch(
        &self,
        shared: &Arc<Shared>,
        build: fn(App) -> Router,
        request: &Value,
    ) -> (u16, Value) {
        let Some(on) = request["on"].as_bool() else {
            return (
                400,
                json!({"ok": false, "message": "send {\"on\": true} or {\"on\": false}"}),
            );
        };
        let network = if on { local_network() } else { None };
        if on && network.is_none() {
            let phone = self.answer(shared);
            let message =
                "This Mac has no Wi-Fi or network address right now. Connect, then switch it on.";
            return (
                400,
                json!({"ok": false, "message": message, "phone": phone}),
            );
        }
        let kept = shared.with_db(|db| {
            keep::Keep::on(db).serve_put("phone", if on { "on" } else { "off" })?;
            match &network {
                Some(network) => keep::Keep::on(db).serve_put("phone_network", &network.cidr),
                None => keep::Keep::on(db).serve_put("phone_network", ""),
            }
        });
        if let Err(why) = kept {
            return (
                400,
                json!({"ok": false, "message": format!("Not switched: {}", why.line)}),
            );
        }
        let said = match &network {
            Some(network) => format!("phone access on: {}", network.label()),
            None => "phone access off".to_string(),
        };
        Logs::new(&shared.state_dir).line(log::SETTINGS, &said);
        let status = self.reconcile(shared, build).await;
        let message = match status.as_str() {
            "off" => "off".to_string(),
            "listening" => format!(
                "listening on {}",
                network.map(|n| n.label()).unwrap_or_default()
            ),
            "port-taken" => "on, but its port is used by another app".to_string(),
            other => other.to_string(),
        };
        (
            200,
            json!({"ok": true, "message": message, "phone": self.answer(shared)}),
        )
    }
}

fn close(inner: &mut Inner) {
    if let Some(stop) = inner.stop.take() {
        let _ = stop.send(true);
    }
    inner.at = None;
}

fn qr(address: &str) -> String {
    use qrcode::render::svg;
    qrcode::QrCode::new(address.as_bytes())
        .map(|code| code.render::<svg::Color>().min_dimensions(200, 200).build())
        .unwrap_or_default()
}

pub async fn follow(
    shared: Arc<Shared>,
    build: fn(App) -> Router,
    mut quit: watch::Receiver<bool>,
) {
    loop {
        shared.phone.reconcile(&shared, build).await;
        tokio::select! {
            _ = quit.changed() => break,
            () = tokio::time::sleep(every()) => {}
        }
    }
    shared.phone.stop();
}
