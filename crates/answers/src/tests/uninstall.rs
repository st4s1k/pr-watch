use crate::uninstall::UninstallAsk;

#[test]
fn an_uninstall_ask_is_sent_as_keep_and_in_app_only() {
    let ask = UninstallAsk {
        keep: true,
        in_app: true,
    };

    let sent = serde_json::to_value(ask).unwrap();

    let mut keys: Vec<&str> = sent
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["inApp", "keep"]);
}
