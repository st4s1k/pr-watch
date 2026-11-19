use super::*;

#[test]
fn the_plist_is_plistlibs_text() {
    let want = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\t<key>EnvironmentVariables</key>\n\t<dict>\n\t\t<key>PATH</key>\n\t\t<string>/a&amp;b:/c&lt;d&gt;:/bin</string>\n\t</dict>\n\
\t<key>KeepAlive</key>\n\t<dict>\n\t\t<key>SuccessfulExit</key>\n\t\t<false/>\n\t</dict>\n\t<key>Label</key>\n\t<string>local.x</string>\n\t<key>ProgramArguments</key>\n\t<array>\n\t\t<string>/t/dev/board-window/target/release/prw-dev</string>\n\t\t<string>tray</string>\n\t</array>\n\
\t<key>RunAtLoad</key>\n\t<true/>\n\t<key>StandardErrorPath</key>\n\t<string>/t/dev/state/boot.log</string>\n\t<key>StandardOutPath</key>\n\t<string>/t/dev/state/boot.log</string>\n</dict>\n</plist>\n";
    assert_eq!(LaunchAgent::plist("local.x", "/t/dev", "/a&b:/c<d>:/bin"), want);
}
