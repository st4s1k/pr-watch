use std::io::{self, Read};

use super::{BodyError, HttpBody};

struct Endless(usize);

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        buf.fill(b'a');
        self.0 += buf.len();
        Ok(buf.len())
    }
}

#[test]
fn loopback_http_allows_only_plain_http_to_loopback_hosts() {
    for allowed in [
        "http://127.0.0.1:8080/x",
        "http://localhost:8080/x",
        "http://[::1]:8080/x",
    ] {
        assert!(HttpBody::is_loopback_http(allowed), "{allowed}");
    }
    for refused in [
        "https://127.0.0.1:8080/x",
        "https://api.github.com/user",
        "http://api.github.com/user",
        "http://127.0.0.1.evil.com/x",
        "http://localhost.evil.com/x",
        "http://192.0.2.1:81/x",
        "ftp://127.0.0.1/x",
        "not a url",
    ] {
        assert!(!HttpBody::is_loopback_http(refused), "{refused}");
    }
}

#[test]
fn read_from_reads_up_to_limit_and_stops_on_oversize_streams() {
    assert_eq!(HttpBody::read_from(&b"hello"[..], 5).unwrap(), b"hello");

    let err = HttpBody::read_from(&b"hello!"[..], 5).unwrap_err();
    assert!(matches!(err, BodyError::TooLarge { limit: 5 }), "{err:?}");

    let mut endless = Endless(0);
    let err = HttpBody::read_from(&mut endless, 32).unwrap_err();
    assert!(matches!(err, BodyError::TooLarge { limit: 32 }), "{err:?}");
    assert_eq!(endless.0, 33);
}
