fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(log) = std::env::var_os("FAKE_INSTALLER_LOG") {
        if let Err(why) =
            testprograms::LineLog::at(log).append(serde_json::Value::from(args.clone()))
        {
            eprintln!("fake installer: log write failed: {why}");
        }
    }
    if args.first().map(String::as_str) == Some("-dv") {
        if let Ok(team) = std::env::var("FAKE_CODESIGN_TEAM") {
            eprintln!("TeamIdentifier={team}");
        }
    }
}
