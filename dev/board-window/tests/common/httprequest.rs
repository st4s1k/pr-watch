use std::io::Read;
use std::net::TcpStream;

pub struct Recorded {
    pub method: String,
    pub target: String,
    pub auth: String,
    pub content_type: String,
    pub body: Vec<u8>,
}

pub fn read_http_request(stream: &mut TcpStream) -> Recorded {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let n = stream.read(&mut chunk).unwrap();
        assert!(n > 0, "unexpected EOF before HTTP headers");
        raw.extend_from_slice(&chunk[..n]);
        if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let head = String::from_utf8_lossy(&raw[..header_end]).into_owned();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("").to_string();
    let mut auth = String::new();
    let mut content_type = String::new();
    let mut content_length: usize = 0;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "authorization" {
                auth = val.to_string();
            } else if key == "content-type" {
                content_type = val.to_string();
            } else if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
        }
    }
    let mut body = raw[header_end..].to_vec();
    while body.len() < content_length {
        let n = stream.read(&mut chunk).unwrap();
        assert!(n > 0, "unexpected EOF before HTTP body");
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);
    Recorded {
        method,
        target,
        auth,
        content_type,
        body,
    }
}
