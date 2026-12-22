fn main() {
    if let Some(log) = std::env::var_os("FAKE_INSTALLER_LOG") {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let _ = testprograms::LineLog::at(log).append(serde_json::Value::from(args));
    }
}
