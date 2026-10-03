// PR Watch starts here: a one-off call (--icon, --notify), else the app (PRWatch.swift).
import AppKit

let arguments = CommandLine.arguments
if arguments.count > 2 && arguments[1] == "--icon" {
    exit(writeIcon(to: arguments[2]))
}
if arguments.count > 1 && arguments[1] == "--notify" {
    exit(notifyOnce(arguments))
}
MainActor.assumeIsolated {
    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    app.setActivationPolicy(.regular)
    app.run()
}
