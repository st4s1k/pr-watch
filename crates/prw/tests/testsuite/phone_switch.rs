//! The phone's switch against the server's own follow loop: the loop checks the switch and the network every few
//! seconds, from the server's first moment, and a press of the switch lands between two of its steps.
use crate::common;

use std::fs;
use std::net::TcpStream;

use common::server::{stops_listening, Server};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

/// On gives a listener and off leaves none, however the press falls among the loop's checks: the loop runs without
/// a pause here, so each of the presses meets a check that read the switch before it.
#[test]
fn a_press_of_the_phone_switch_holds_against_a_check_that_read_the_switch_before_it() {
    let s = Sandbox::new(PRW);
    let network = s.state().join("network.json");
    fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let server = Server::start(
        &s,
        &[("PRW_NETWORK", net.as_str()), ("PRW_PHONE_EVERY", "0.001")],
    );
    let to = format!("[::1]:{}", server.port);
    for round in 0..30 {
        let on = server.api("POST", "/api/phone", &json!({"on": true}));
        assert_eq!(
            on.json()["phone"]["status"],
            "listening",
            "round {round}: {}",
            on.body
        );
        assert!(
            TcpStream::connect(&to).is_ok(),
            "round {round}: on, and nothing listens"
        );
        let off = server.api("POST", "/api/phone", &json!({"on": false}));
        assert_eq!(off.json()["phone"]["status"], "off", "round {round}");
        assert!(
            stops_listening(&to),
            "round {round}: off, and the listener is still there"
        );
    }
}
