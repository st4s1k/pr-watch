// PR Watch, the desktop app: a window with the dashboard and a menu-bar item with the "your turn" count. A click on
// the item opens its panel (the server's /panel page in a panel under the icon); a right click or Control-click the plain menu.
//
// The dashboard is the local Python server (dashboard/server.py): the app starts it, or finds the one already
// running (the server prints its address either way), and shows it in a WKWebView. The watcher stays a
// LaunchAgent; the app only reads /api/summary (every 30 s, at once after a press that changes the icon) and presses
// the same buttons as the page.
// The pr-watch files are Contents/Resources/pr-watch (a release app), or the git checkout named by PRWatchHome
// in Info.plist (the app install.sh puts on the Desktop; PRWatchConfig is its config.json).
//
//   PR Watch                         the app
//   PR Watch --notify --title T --message M [--subtitle S] [--url U] [--group G]
//                                    one notification in the app's name, then exit (prwatch.notify runs it;
//                                    exit 2: macOS has not asked yet, it falls back to the old way; exit 3: the
//                                    person turned them off for the app, so nothing else sends it)
//   PR Watch --icon <file.png>       draws the app icon, 1024 px (bin/build-app.sh makes the .icns from it)
//   PR Watch --relaunched shown|hidden   the app after an update swapped it (it relaunches itself): in the
//                                    background, its window back only if it was open
//
// bin/build-app.sh compiles this file with swiftc; there is no Xcode project.
import AppKit
import ServiceManagement
import UserNotifications
import WebKit

let bundleName = Bundle.main.object(forInfoDictionaryKey: "CFBundleName") as? String ?? "PR Watch"
let checkoutHome = Bundle.main.object(forInfoDictionaryKey: "PRWatchHome") as? String
let home = checkoutHome ?? (Bundle.main.resourcePath ?? "") + "/pr-watch"
let configOverride = Bundle.main.object(forInfoDictionaryKey: "PRWatchConfig") as? String
let python = "/usr/bin/python3"
let relaunched = option("--relaunched", in: CommandLine.arguments)

// ---------- the icon: a pull-request glyph on a blue-to-teal square ----------

func drawGlyph(in rect: NSRect, color: NSColor, weight: CGFloat) {
    // drawn on a 100 x 100 grid, y down (the image is flipped)
    let unit = rect.width / 100
    func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: rect.minX + x * unit, y: rect.minY + y * unit) }
    color.setStroke()
    let path = NSBezierPath()
    path.lineWidth = weight * unit
    path.lineCapStyle = .round
    path.lineJoinStyle = .round
    for (x, y) in [(28.0, 20.0), (28.0, 80.0), (72.0, 80.0)] {
        path.appendOval(in: NSRect(x: p(x - 9, y - 9).x, y: p(x - 9, y - 9).y, width: 18 * unit, height: 18 * unit))
    }
    path.move(to: p(28, 29)); path.line(to: p(28, 71))
    path.move(to: p(72, 71)); path.line(to: p(72, 38))
    path.curve(to: p(56, 20), controlPoint1: p(72, 26), controlPoint2: p(66, 20))
    path.line(to: p(48, 20))
    path.move(to: p(56, 11)); path.line(to: p(47, 20)); path.line(to: p(56, 29))
    path.stroke()
}

func appIcon(size: CGFloat) -> NSImage {
    NSImage(size: NSSize(width: size, height: size), flipped: true) { bounds in
        let inset = bounds.width * 0.1
        let square = bounds.insetBy(dx: inset, dy: inset)
        let shape = NSBezierPath(roundedRect: square, xRadius: square.width * 0.225, yRadius: square.width * 0.225)
        NSGradient(starting: NSColor(red: 0.11, green: 0.39, blue: 0.93, alpha: 1),
                   ending: NSColor(red: 0.05, green: 0.65, blue: 0.64, alpha: 1))?.draw(in: shape, angle: 90)
        drawGlyph(in: square.insetBy(dx: square.width * 0.2, dy: square.width * 0.2), color: .white, weight: 8)
        return true
    }
}

/// What the menu-bar icon says in its bottom right corner: paused (an amber pause badge) or shut down (a red power one).
enum MenuBadge { case paused, off }

/// The menu-bar glyph, a template the menu bar tints and greys. A badge (paused, shut down) or a critical error's red
/// dot top right keep their colours in both menu-bar appearances, so the image draws its own: the glyph in the menu
/// bar's text colour at draw time (never the dashboard's theme), faded when greyed, and each mark with a ring cut out
/// of the glyph so it reads on it. Drawn on the 100 x 100 grid of the accepted mockup, the badge moved in to fit.
func menuBarIcon(badge: MenuBadge? = nil, dot: Bool = false, grey: Bool = false) -> NSImage {
    let image = NSImage(size: NSSize(width: 18, height: 18), flipped: true) { bounds in
        let unit = bounds.width / 100
        func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: bounds.minX + x * unit, y: bounds.minY + y * unit) }
        func circle(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat) -> NSBezierPath {
            NSBezierPath(ovalIn: NSRect(x: p(x - r, y - r).x, y: p(x - r, y - r).y, width: 2 * r * unit, height: 2 * r * unit))
        }
        func mark(_ x: CGFloat, _ y: CGFloat, _ r: CGFloat, ring: CGFloat, _ fill: NSColor) {
            NSGraphicsContext.current?.compositingOperation = .clear       // the ring: the menu bar shows through
            circle(x, y, r + ring).fill()
            NSGraphicsContext.current?.compositingOperation = .sourceOver
            fill.setFill()
            circle(x, y, r).fill()
        }
        let plain = badge == nil && !dot
        let ink: NSColor = plain ? .black : NSColor.labelColor.withAlphaComponent(grey ? 0.45 : 1)
        drawGlyph(in: bounds.insetBy(dx: 1.5, dy: 1.5), color: ink, weight: 10)
        if badge == .paused {
            mark(80, 80, 20, ring: 3, NSColor(red: 0.89, green: 0.65, blue: 0.18, alpha: 1))
            NSColor(white: 0.11, alpha: 1).setFill()
            for x: CGFloat in [72, 82.5] {
                NSBezierPath(roundedRect: NSRect(x: p(x, 70).x, y: p(x, 70).y, width: 5.5 * unit, height: 20 * unit),
                             xRadius: 2 * unit, yRadius: 2 * unit).fill()
            }
        } else if badge == .off {
            mark(80, 80, 20, ring: 3, NSColor(red: 0.90, green: 0.33, blue: 0.29, alpha: 1))
            let power = NSBezierPath()
            power.lineWidth = 4.5 * unit
            power.lineCapStyle = .round
            power.move(to: p(80, 68)); power.line(to: p(80, 78))
            let arc = NSBezierPath()                                     // its own path: no line to the arc's start
            arc.appendArc(withCenter: p(80, 81.5), radius: 11 * unit, startAngle: 223, endAngle: -47, clockwise: true)
            power.append(arc)
            NSColor.white.setStroke()
            power.stroke()
        }
        if dot { mark(86, 12, 12, ring: 2.5, NSColor(red: 0.90, green: 0.33, blue: 0.29, alpha: 1)) }
        return true
    }
    image.isTemplate = badge == nil && !dot
    return image
}

func writeIcon(to path: String) -> Int32 {
    let side = 1024
    guard let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
                                        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                                        bytesPerRow: 0, bitsPerPixel: 0) else { return 1 }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    appIcon(size: CGFloat(side)).draw(in: NSRect(x: 0, y: 0, width: side, height: side))
    NSGraphicsContext.restoreGraphicsState()
    guard let png = bitmap.representation(using: .png, properties: [:]),
          (try? png.write(to: URL(fileURLWithPath: path))) != nil else { return 1 }
    return 0
}

// ---------- --notify: one notification, posted in the app's name ----------

func option(_ name: String, in args: [String]) -> String? {
    guard let at = args.firstIndex(of: name), at + 1 < args.count else { return nil }
    return args[at + 1]
}

func notifyOnce(_ args: [String]) -> Int32 {
    let center = UNUserNotificationCenter.current()
    let done = DispatchSemaphore(value: 0)
    var asked = UNAuthorizationStatus.notDetermined
    center.getNotificationSettings { settings in
        asked = settings.authorizationStatus
        done.signal()
    }
    guard done.wait(timeout: .now() + 10) == .success, asked != .notDetermined else { return 2 }
    if asked == .denied { return 3 }
    let content = UNMutableNotificationContent()
    content.title = option("--title", in: args) ?? bundleName
    content.body = option("--message", in: args) ?? ""
    content.subtitle = option("--subtitle", in: args) ?? ""
    content.sound = .default
    if let url = option("--url", in: args) { content.userInfo = ["url": url] }
    let group = option("--group", in: args)
    if let group = group { content.threadIdentifier = group }
    // the same group replaces the older notification, as terminal-notifier's -group does
    let request = UNNotificationRequest(identifier: group ?? UUID().uuidString, content: content, trigger: nil)
    var failed = false
    center.add(request) { error in
        failed = error != nil
        done.signal()
    }
    guard done.wait(timeout: .now() + 10) == .success, !failed else { return 1 }
    return 0
}

// ---------- the app ----------

struct Summary: Decodable {
    let configured: Bool
    let yourTurn: Int
    let paused: Bool
    let off: Bool?                         // Shut down on the dashboard (an older server leaves it out)
    let running: [String]?                 // the review passes this Mac runs ("api #209"): Quit names them first
    let manual: Bool?                      // Manual: only Check now checks (the icon greys)
    let critical: Bool?                    // an open critical error (a red dot on the icon)
    let since: String?                     // paused or shut down since ("21:50"), for the icon's tooltip
    let checking: Bool
    let update: String?
    let poke: String?                      // a file the server touches at each press (an older server leaves it out)
}

/// The icon's panel. It never activates the app: that would take you to the Space of the dashboard window (the
/// desktop), so it opens on the Space you are on, also over a full-screen app. It still takes the keys.
final class MenuPanel: NSPanel {
    var dismiss: @MainActor () -> Void = {}
    override var canBecomeKey: Bool { true }
    override func cancelOperation(_ sender: Any?) { dismiss() }   // Escape the page did not use
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate,
                         UNUserNotificationCenterDelegate, WKScriptMessageHandler {
    var window: NSWindow!
    var web: WKWebView!
    var logsWindow: NSWindow?                             // the Logs window (window.open of /logs), while it is open
    var logsWeb: WKWebView?
    var titleWatch: NSKeyValueObservation?
    let status = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    let menu = NSMenu()
    var panel: MenuPanel?                                 // the icon's panel: /panel, closed by a click outside it
    var panelWeb: WKWebView?
    var panelSpot = NSRect.zero                           // the icon, on the screen: the panel hangs under it
    var panelScreen: NSScreen?                            // the icon's screen, as it opened
    var panelOpened = Date.distantPast
    var panelWatch: [Any] = []                            // while it is open: clicks outside it
    var spaceWatch: NSObjectProtocol?                     // while it is open: a change of Space
    var panelWaiting = false                              // the panel shows "Starting…" until the server answers
    var panelClosed = Date.distantPast                    // a click on the icon while it is open only closes it
    var dashboard: URL?                                   // http://127.0.0.1:<port>/?t=<token>
    var starting = false
    var misses = 0                                        // /api/summary calls in a row that got no answer
    var summary: Summary?
    var pokeFile: String?                                 // the server's: touched at a press in any page, read every 2 s
    var pokeStamp: String?
    var loginLaunch = false
    var retried = false                                   // the page did not load once: the server was started again
    var failure: String?                                  // the server printed this instead of its address
    var relaunching = false                               // an update swapped the app: it quits without asking
    var uninstalling = false                              // Uninstall PR Watch… runs: its server stops, none starts again
    var uninstalled = false                               // it ran: any quit (or closing the window) ends the app
    var trashOnQuit = false                               // it ran from this app's page: the quit moves the app to the Trash
    var quitting = false                                  // Quit stops everything first (pr-watch-ctl.sh quit), then quits
    var quitAsked = false                                 // the panel already asked about the running review: no second question
    var stopped = false                                   // that stop is done: the quit goes now
    var serverTask: Process?                              // the dashboard it started: Quit stops it, also with no config
    var uninstallSignals: [DispatchSourceSignal] = []     // an uninstall run elsewhere (a browser, uninstall.sh) tells it so
    let binary = Bundle.main.executablePath ?? ""
    lazy var binaryStamp = stamp(of: binary)
    let logFile = FileManager.default.homeDirectoryForCurrentUser
        .appendingPathComponent("Library/Logs/\(bundleName)/dashboard.log")
    lazy var log: FileHandle? = openLog()

    func applicationWillFinishLaunching(_ notification: Notification) {
        UNUserNotificationCenter.current().delegate = self   // before launch ends: a click may have launched it
        let event = NSAppleEventManager.shared().currentAppleEvent
        loginLaunch = event?.eventID == AEEventID(kAEOpenApplication)
            && event?.paramDescriptor(forKeyword: AEKeyword(keyAEPropData))?.enumCodeValue
            == OSType(keyAELaunchedAsLogInItem)
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let path = Bundle.main.bundlePath
        if path.contains("/AppTranslocation/") || path.hasPrefix("/Volumes/") {
            stop("Move \(bundleName) to Applications first",
                 "Drag \(bundleName) from the disk image to the Applications folder, then open it from there.")
            return
        }
        if !toolsInstalled() {
            let alert = NSAlert()
            alert.messageText = "\(bundleName) needs Python 3 from Apple's Command Line Tools"
            alert.informativeText = "They are free, from Apple. Install them, then open \(bundleName) again."
            alert.addButton(withTitle: "Install")
            alert.addButton(withTitle: "Quit")
            if alert.runModal() == .alertFirstButtonReturn { run("/usr/bin/xcode-select", ["--install"]) }
            NSApp.terminate(nil)
            return
        }
        _ = binaryStamp
        listenForUninstall()
        buildMainMenu()
        buildWindow()
        status.isVisible = true                           // an icon hidden by an older version's Quit comes back
        status.button?.image = menuBarIcon()
        status.button?.imagePosition = .imageLeft
        status.button?.target = self                      // a click: the panel; a right click: the menu
        status.button?.action = #selector(statusClicked(_:))
        status.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        rebuildMenu()
        if relaunched == nil { reopenWatcher() }          // an update's relaunch: the watcher was never stopped
        if checkoutHome == nil {   // a checkout's app sends no notifications and opens at login only when asked
            UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { _, _ in }
            if !UserDefaults.standard.bool(forKey: "loginItemAsked") {   // open at login, once by default
                UserDefaults.standard.set(true, forKey: "loginItemAsked")
                registerLogin()
            }
        }
        startServer { [weak self] in
            guard let self = self else { return }
            switch relaunched {
            case "shown": self.show(hash: nil, activate: false)   // back as it was, behind what you work in
            case "hidden": break
            default: if !self.loginLaunch { self.showDashboard(nil) }
            }
            self.poll()
        }
        Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.poll() }
        }
        Timer.scheduledTimer(withTimeInterval: 2, repeats: true) { [weak self] _ in   // a stat, no network
            Task { @MainActor in
                if self?.relaunchIfSwapped() == false { self?.pokedSince() }
            }
        }
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if quitting { return false }                      // its Quit runs: the dashboard is being stopped
        showDashboard(nil)
        return true
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    // ---------- the dashboard server ----------

    func toolsInstalled() -> Bool {
        // /usr/bin/python3 is only a stub until the Command Line Tools (or Xcode) are installed
        run("/usr/bin/xcode-select", ["-p"]) == 0 && FileManager.default.isExecutableFile(atPath: python)
    }

    @discardableResult
    func run(_ tool: String, _ args: [String]) -> Int32 {
        let task = Process()
        task.executableURL = URL(fileURLWithPath: tool)
        task.arguments = args
        task.standardOutput = FileHandle.nullDevice
        task.standardError = FileHandle.nullDevice
        guard (try? task.run()) != nil else { return -1 }
        task.waitUntilExit()
        return task.terminationStatus
    }

    func environment() -> [String: String] {
        var env = ProcessInfo.processInfo.environment
        let user = FileManager.default.homeDirectoryForCurrentUser.path
        // a Finder launch has a bare PATH: gh and claude live in Homebrew's folders or ~/.local/bin
        env["PATH"] = "\(user)/.local/bin:/opt/homebrew/bin:/usr/local/bin:" + (env["PATH"] ?? "/usr/bin:/bin:/usr/sbin:/sbin")
        env["PYTHONDONTWRITEBYTECODE"] = "1"             // nothing is written into the app
        if let config = configOverride { env["PR_WATCH_CONFIG"] = config }
        return env
    }

    func openLog() -> FileHandle? {
        try? FileManager.default.createDirectory(at: logFile.deletingLastPathComponent(), withIntermediateDirectories: true)
        if !FileManager.default.fileExists(atPath: logFile.path) {
            FileManager.default.createFile(atPath: logFile.path, contents: nil)
        }
        let handle = try? FileHandle(forWritingTo: logFile)
        _ = try? handle?.seekToEnd()
        return handle
    }

    /// Starts dashboard/server.py, or finds the one already running: either way it prints its address.
    /// Anything else (a Python error, a licence to accept) is logged; a server that ends without an address is
    /// shown by its last line (a traceback's says what went wrong), once until a start works.
    func startServer(then done: @escaping @MainActor () -> Void) {
        if starting || uninstalling || quitting { return }   // an uninstall or Quit stopped it: it stays stopped
        starting = true
        let task = Process()
        task.executableURL = URL(fileURLWithPath: python)
        task.arguments = [home + "/dashboard/server.py"]
        task.environment = environment()
        task.currentDirectoryURL = URL(fileURLWithPath: home)
        let pipe = Pipe()
        task.standardOutput = pipe
        task.standardError = pipe
        let log = self.log
        do { try task.run() } catch { starting = false; return }
        serverTask = task
        DispatchQueue.global().async {
            let output = pipe.fileHandleForReading
            var head = Data()                             // what came and is not a whole line yet
            var found: URL? = nil
            var line = ""                                 // the last line that was not the address
            reading: while true {
                let chunk = output.availableData
                if chunk.isEmpty { break }                // it ended
                head.append(chunk)
                while let end = head.firstIndex(of: 10) {
                    let text = String(decoding: head[..<end], as: UTF8.self).trimmingCharacters(in: .whitespaces)
                    let next = head.index(after: end)
                    if text.hasPrefix("http://127.0.0.1:") {
                        found = URL(string: text.replacingOccurrences(of: "/setup?t=", with: "/?t="))
                        head = Data(head[end...])         // never the address: it carries the token
                        break reading
                    }
                    log?.write(head[..<next])
                    if !text.isEmpty { line = text }
                    head = Data(head[next...])
                }
            }
            let rest = String(decoding: head, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
            if found == nil && !rest.isEmpty { line = rest.components(separatedBy: "\n").last ?? rest }
            log?.write(head)
            let address = found, last = line
            Task { @MainActor in
                self.starting = false
                self.dashboard = address
                self.misses = 0
                if address != nil {
                    self.failure = nil
                    done()
                    return
                }
                let first = self.failure == nil
                self.failure = last.isEmpty ? "It stopped without a message." : last
                self.rebuildMenu()
                if first && !self.quitting { self.serverFailed() }   // Quit stopped it before its address
            }
            while true {                                  // the rest of the server's output goes to the log
                let chunk = output.availableData
                if chunk.isEmpty { break }
                log?.write(chunk)
            }
        }
    }

    func api(_ path: String, post body: [String: Any]? = nil, timeout: TimeInterval? = nil,
             then done: @escaping @MainActor (Data?) -> Void) {
        guard let base = dashboard, var parts = URLComponents(url: base, resolvingAgainstBaseURL: false) else {
            done(nil); return
        }
        parts.path = path
        guard let url = parts.url else { done(nil); return }
        var request = URLRequest(url: url, timeoutInterval: timeout ?? (body == nil ? 20 : 180))
        if let body = body {
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = try? JSONSerialization.data(withJSONObject: body)
        }
        URLSession.shared.dataTask(with: request) { data, response, _ in
            let ok = (response as? HTTPURLResponse).map { $0.statusCode < 500 } ?? false
            Task { @MainActor in done(ok ? data : nil) }
        }.resume()
    }

    func poll() {
        if uninstalling || quitting { return }
        if relaunchIfSwapped() { return }                 // an update swapped the app
        api("/api/summary") { data in
            guard let data = data, let found = try? JSONDecoder().decode(Summary.self, from: data) else {
                self.misses += 1
                self.summary = nil
                self.rebuildMenu()
                if self.misses >= 2 { self.startServer { self.poll() } }   // it stopped: start it again
                return
            }
            self.misses = 0
            self.summary = found
            if let file = found.poke, file != self.pokeFile {   // its first answer: from now on a press shows in 2 s
                self.pokeFile = file
                self.pokeStamp = self.poked(file)
            }
            self.rebuildMenu()
        }
    }

    /// A press in a browser tab (Pause, Resume, Shut down, Power on, Check now, the hours, the interval): the server
    /// touched its file, so the icon reads the state again now, not at the next 30 s read.
    func pokedSince() {
        guard let file = pokeFile else { return }
        let now = poked(file)
        if now == pokeStamp { return }
        pokeStamp = now
        if now != nil { poll() }
    }

    /// The press's time to the ms the server wrote: a file's date reads to the second, two presses in it would be one.
    func poked(_ file: String) -> String? { try? String(contentsOfFile: file, encoding: .utf8) }

    /// An update swapped the app: it restarts within seconds of the swap, every 2 s and at each poll.
    @discardableResult
    func relaunchIfSwapped() -> Bool {
        if uninstalling || relaunching { return relaunching }
        guard let now = stamp(of: binary), now != binaryStamp else { return false }   // nil: mid-swap
        relaunch()
        return true
    }

    func stamp(of path: String) -> String? {
        guard let info = try? FileManager.default.attributesOfItem(atPath: path) else { return nil }   // mid-swap
        return "\(info[.systemFileNumber] ?? 0) \(info[.modificationDate] ?? 0)"
    }

    /// In the background, with its window only if it was open: an update never jumps in front of your work.
    func relaunch() {
        let wait = "while kill -0 \(ProcessInfo.processInfo.processIdentifier) 2>/dev/null; do sleep 0.2; done; "
            + "open -g \"$0\" --args --relaunched \"$1\""
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/sh")
        task.arguments = ["-c", wait, Bundle.main.bundlePath, window.isVisible ? "shown" : "hidden"]
        try? task.run()
        relaunching = true                                // the old app goes now: its page cannot keep it
        NSApp.terminate(nil)
    }

    func serverFailed() {
        let alert = NSAlert()
        alert.messageText = "The dashboard did not start"
        alert.informativeText = (failure ?? "") + "\n\nThe rest is in ~/Library/Logs/\(bundleName)/dashboard.log."
        alert.addButton(withTitle: "Open the Log")
        alert.addButton(withTitle: "OK")
        NSApp.activate(ignoringOtherApps: true)
        if alert.runModal() == .alertFirstButtonReturn { NSWorkspace.shared.open(logFile) }
    }

    func stop(_ title: String, _ text: String) {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = text
        alert.addButton(withTitle: "Quit")
        alert.runModal()
        NSApp.terminate(nil)
    }

    // ---------- the window ----------

    func buildWindow() {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()             // the theme the page keeps
        config.preferences.javaScriptCanOpenWindowsAutomatically = true   // the login page, opened after a wait
        config.userContentController.add(self, name: "app")   // the grey page's Open the log, its server gone
        web = WKWebView(frame: .zero, configuration: config)
        web.navigationDelegate = self
        web.uiDelegate = self
        window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1280, height: 860),
                          styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.title = bundleName
        window.contentView = web
        window.minSize = NSSize(width: 480, height: 400)
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()
        window.setFrameAutosaveName("Dashboard")
        titleWatch = web.observe(\.title) { [weak self] view, _ in
            Task { @MainActor in
                if let title = view.title, !title.isEmpty { self?.window.title = title }
            }
        }
    }

    /// Leaving a setup run again (closing the window, Quit, Settings…, Update to …) is its Cancel: the page's
    /// prwatchBeforeClose() asks first when an answer is not saved, in the window brought to the front, and says
    /// whether to go (Keep editing: no). Any other page, and a page that cannot answer, goes at once.
    func leaveSetup(then go: @escaping @MainActor (Bool) -> Void) {
        guard let web = web, web.url?.path == "/setup" else { go(true); return }
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
        let ask = "return typeof prwatchBeforeClose !== 'function' || await prwatchBeforeClose()"
        web.callAsyncJavaScript(ask, arguments: [:], in: nil, in: .page) { result in
            if case .success(let close as Bool) = result, !close { go(false); return }   // Keep editing
            go(true)
        }
    }

    func windowShouldClose(_ sender: NSWindow) -> Bool {
        if uninstalled { NSApp.terminate(nil); return false }
        guard sender === window, web.url?.path == "/setup" else { return true }
        leaveSetup { close in if close { sender.close() } }   // close() does not ask again
        return false
    }

    /// Quit (⌘Q, the menus, the panel, a logout) stops everything of PR Watch, then quits: the watcher off as Shut
    /// down (marked "quit": the next start powers it on), the review sessions and the timer ended, the dashboard
    /// stopped. A running review is named first (Quit / Cancel), and a changed setup asks before that. An update's
    /// relaunch and an uninstall go at once, on their own paths.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if relaunching || uninstalled || uninstalling || stopped || window == nil { return .terminateNow }   // nil: it
        // never started (moved out of the disk image first, no Command Line Tools)
        if quitting { return .terminateLater }            // its stop runs: that one answers
        let asked = quitAsked
        quitAsked = false
        let answer: @MainActor (Bool) -> Void = { quit in sender.reply(toApplicationShouldTerminate: quit) }
        let reason = NSAppleEventManager.shared().currentAppleEvent?
            .attributeDescriptor(forKeyword: AEKeyword(kAEQuitReason))?.typeCodeValue
        let loggingOut = reason.map { [kAELogOut, kAEReallyLogOut, kAEShowRestartDialog, kAEShowShutdownDialog,
                                       kAERestart, kAEShutDown].map { OSType($0) }.contains($0) } ?? false
        leaveSetup { go in
            guard go else { answer(false); return }
            self.askQuit(loggingOut: loggingOut, asked: asked) { yes in
                guard yes else { answer(false); return }
                self.stopEverything { answer(true) }
            }
        }
        return .terminateLater
    }

    /// A review running on this Mac: Quit / Cancel, as Shut down asks. None, a logout or restart, or the panel's own
    /// question already answered: yes at once.
    func askQuit(loggingOut: Bool, asked: Bool, then go: @escaping @MainActor (Bool) -> Void) {
        if loggingOut || asked { go(true); return }
        api("/api/summary", timeout: 5) { data in
            let fresh = data.flatMap { try? JSONDecoder().decode(Summary.self, from: $0) }
            let running = (fresh ?? self.summary)?.running ?? []
            if running.isEmpty { go(true); return }
            let names = running.count == 1 ? running[0]
                : running.dropLast().joined(separator: ", ") + " and " + running[running.count - 1]
            let alert = NSAlert()
            alert.messageText = "Quit \(bundleName)?"
            alert.informativeText = (running.count == 1 ? "A review of \(names) is running: it stops now."
                                     : "Reviews of \(names) are running: they stop now.")
                + " Checks, reviews and updates stop until you open \(bundleName) again."
            alert.addButton(withTitle: "Quit")
            alert.addButton(withTitle: "Cancel")
            NSApp.activate(ignoringOtherApps: true)
            go(alert.runModal() == .alertFirstButtonReturn)
        }
    }

    /// pr-watch-ctl.sh quit, out of sight: the app's windows, panel and icon go at once; it quits when the stop is
    /// done (a running check is waited for, up to 45 s), or after 2 min whatever it still does.
    func stopEverything(then done: @escaping @MainActor () -> Void) {
        quitting = true
        closePanel()
        logsWindow?.orderOut(nil)
        window.orderOut(nil)
        // removed, never isVisible = false: macOS keeps that in the app's defaults and the next launch had no icon
        NSStatusBar.system.removeStatusItem(status)
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/bash")
        task.arguments = [home + "/bin/pr-watch-ctl.sh", "quit"]
        var env = environment()
        env["PR_WATCH_ANY_CONFIG"] = "1"                  // a config.json with a typo: everything stops all the same
        task.environment = env
        task.currentDirectoryURL = URL(fileURLWithPath: home)
        let log = self.log
        let server = serverTask
        let finish: @MainActor () -> Void = { [weak self] in
            guard let self = self, !self.stopped else { return }
            self.stopped = true
            if server?.isRunning == true { server?.terminate() }   // no config yet: the setup's dashboard
            done()
        }
        DispatchQueue.global().async {
            let pipe = Pipe()
            task.standardOutput = pipe
            task.standardError = pipe
            if (try? task.run()) != nil {
                let output = pipe.fileHandleForReading.readDataToEndOfFile()
                task.waitUntilExit()
                log?.write(Data("Quit: ".utf8) + output)
            }
            Task { @MainActor in finish() }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 120) { finish() }
    }

    /// The app's start (by hand or at login): a watcher its last Quit turned off goes on again; one you shut down
    /// yourself stays off until Power on (pr-watch-ctl.sh reopen tells them apart).
    func reopenWatcher() {
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/bash")
        task.arguments = [home + "/bin/pr-watch-ctl.sh", "reopen"]
        task.environment = environment()
        task.currentDirectoryURL = URL(fileURLWithPath: home)
        task.standardOutput = log ?? FileHandle.nullDevice
        task.standardError = log ?? FileHandle.nullDevice
        task.terminationHandler = { [weak self] _ in Task { @MainActor in self?.poll() } }
        try? task.run()
    }

    @objc func showDashboard(_ sender: Any?) { show(hash: nil, activate: true) }

    // Settings… (both menus) and Update to … (the menu-bar menu) load the dashboard over the page: a setup with
    // changes asks first
    @objc func showSettings(_ sender: Any?) { leaveSetup { go in if go { self.show(hash: "settings", activate: true) } } }

    func show(hash: String?, activate: Bool) {
        guard let base = dashboard else {
            startServer { self.show(hash: hash, activate: activate) }
            return
        }
        var target = base
        if let hash = hash, var parts = URLComponents(url: base, resolvingAgainstBaseURL: false) {
            parts.fragment = hash
            target = parts.url ?? base
        }
        let here = web.url
        if here == nil || here?.host != base.host || here?.port != base.port || hash != nil {
            web.load(URLRequest(url: target))
        }
        if activate {
            window.makeKeyAndOrderFront(nil)
            NSApp.activate(ignoringOtherApps: true)
        } else {
            window.orderBack(nil)
        }
    }

    @objc func reload(_ sender: Any?) { web.reload() }

    /// One of the app's own pages from the panel, in the dashboard window, brought to the front.
    func showPage(_ url: URL) {
        if web.url != url { web.load(URLRequest(url: url)) }
        else { web.evaluateJavaScript("dispatchEvent(new HashChangeEvent('hashchange'))") }   // the same card again: it flashes
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    // ---------- the menu-bar icon's panel ----------

    @objc func statusClicked(_ sender: Any?) {
        let event = NSApp.currentEvent
        if event?.type == .rightMouseUp || event?.modifierFlags.contains(.control) == true {
            closePanel()
            status.menu = menu                            // the plain menu, as it always was
            status.button?.performClick(nil)
            status.menu = nil
            return
        }
        if panel?.isVisible == true { closePanel(); return }
        if Date().timeIntervalSince(panelClosed) < 0.3 { return }   // the press that closed it (outside the panel)
        guard let button = status.button, let spot = button.window?.convertToScreen(button.convert(button.bounds, to: nil))
        else { return }
        let view = panelWeb ?? buildPanel()
        loadPanel()
        openPanel(under: spot)
        view.evaluateJavaScript("typeof panelShown === 'function' && panelShown(true)")
    }

    /// Under the icon, on the Space you are on, without activating the app; it closes on a click outside it, Escape,
    /// another app in front (it stops being key) or a change of Space.
    func openPanel(under spot: NSRect) {
        guard let panel = panel else { return }
        stopPanelWatch()
        panelSpot = spot
        panelScreen = NSScreen.screens.first { $0.frame.intersects(spot) } ?? NSScreen.main
        panelOpened = Date()
        poll()                                            // the icon too reads the state now, as the panel does
        placePanel(height: panel.frame.height)
        panel.makeKeyAndOrderFront(nil)                   // key for its keys; the app stays inactive
        panel.makeFirstResponder(panelWeb)
        let icon = status.button?.window?.windowNumber ?? -1
        let clicks: NSEvent.EventTypeMask = [.leftMouseDown, .rightMouseDown, .otherMouseDown]
        panelWatch = [
            NSEvent.addGlobalMonitorForEvents(matching: clicks) { [weak self] _ in   // another app's window
                Task { @MainActor in self?.closePanel() }
            } as Any,
            NSEvent.addLocalMonitorForEvents(matching: clicks) { [weak self] event in   // the dashboard or Logs window
                let number = event.windowNumber                                     // (the icon toggles it itself)
                Task { @MainActor in
                    if let self = self, number != self.panel?.windowNumber, number != icon { self.closePanel() }
                }
                return event
            } as Any,
        ].compactMap { $0 }
        spaceWatch = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.activeSpaceDidChangeNotification, object: nil, queue: .main) { [weak self] _ in
            Task { @MainActor in   // the click on another display's icon may change the Space as it opens
                if let self = self, Date().timeIntervalSince(self.panelOpened) > 0.5 { self.closePanel() }
            }
        }
    }

    func stopPanelWatch() {
        panelWatch.forEach { NSEvent.removeMonitor($0) }
        panelWatch = []
        if let watch = spaceWatch { NSWorkspace.shared.notificationCenter.removeObserver(watch) }
        spaceWatch = nil
    }

    func windowDidResignKey(_ notification: Notification) {   // Cmd-Tab or another app in front: the panel closes
        if notification.object as? NSWindow === panel { closePanel() }
    }

    /// Centred under the icon, kept on its screen; its top stays where it is as the page's height changes.
    func placePanel(height: CGFloat) {
        guard let panel = panel else { return }
        let screen = (panelScreen ?? NSScreen.main)?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let width: CGFloat = 300
        let x = min(max(panelSpot.midX - width / 2, screen.minX + 8), screen.maxX - width - 8)
        panel.setFrame(NSRect(x: x, y: panelSpot.minY - 6 - height, width: width, height: height), display: true)
        panel.invalidateShadow()
    }

    /// Closed: the page asks nothing until it opens again.
    func closePanel() {
        stopPanelWatch()                                  // also when it went with the app (Hide)
        guard let panel = panel, panel.isVisible else { return }
        panel.orderOut(nil)
        panelClosed = Date()
        panelWeb?.evaluateJavaScript("typeof panelShown === 'function' && panelShown(false)")
    }

    func buildPanel() -> WKWebView {
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .default()             // the dashboard's storage: the theme you picked
        config.preferences.javaScriptCanOpenWindowsAutomatically = true   // Logs: the Logs window
        config.userContentController.add(self, name: "panel")   // its height, Quit
        let view = WKWebView(frame: NSRect(x: 0, y: 0, width: 300, height: 480), configuration: config)
        view.navigationDelegate = self
        view.uiDelegate = self
        view.autoresizingMask = [.width, .height]
        let back = NSVisualEffectView(frame: view.frame)  // the popover's look: its material, rounded corners
        back.material = .popover
        back.state = .active
        back.wantsLayer = true
        back.layer?.cornerRadius = 10
        back.layer?.masksToBounds = true
        back.addSubview(view)
        let panel = MenuPanel(contentRect: view.frame, styleMask: [.borderless, .nonactivatingPanel],
                              backing: .buffered, defer: true)
        panel.collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .transient]   // over a full-screen app
        panel.level = .popUpMenu
        panel.hidesOnDeactivate = false                   // it closes by its own rules (openPanel)
        panel.isReleasedWhenClosed = false
        panel.isOpaque = false
        panel.backgroundColor = .clear
        panel.hasShadow = true
        panel.contentView = back
        panel.dismiss = { [weak self] in self?.closePanel() }
        panel.delegate = self
        self.panel = panel
        panelWeb = view
        return view
    }

    /// /panel of the running server; before it answers, "Starting…" and a new try once it is up.
    func loadPanel() {
        guard let view = panelWeb else { return }
        guard let base = dashboard, var parts = URLComponents(url: base, resolvingAgainstBaseURL: false) else {
            panelStarting(); return
        }
        parts.path = "/panel"
        parts.fragment = nil
        guard let url = parts.url else { return }
        if view.url != url || panelWaiting { panelWaiting = false; view.load(URLRequest(url: url)) }
    }

    func panelStarting() {
        guard let view = panelWeb, !panelWaiting else { return }
        panelWaiting = true
        view.loadHTMLString("<body style=\"font: 13px -apple-system; color: gray; text-align: center; padding-top: 60px;"
            + " background: transparent\">Starting…</body>", baseURL: nil)
        placePanel(height: 160)
        let retry = { [weak self] in                      // closed meanwhile: the next click loads it
            guard let self = self, self.panelWaiting, self.panel?.isVisible == true else { return }
            self.panelWaiting = false
            self.loadPanel()
        }
        if dashboard == nil && !starting { startServer { retry() } }
        else { DispatchQueue.main.asyncAfter(deadline: .now() + 2) { retry() } }   // a start under way: it answers soon
    }

    /// The page says its height (the panel fits it, up to most of the screen), or asks to quit the app; the window's
    /// page asks to open the dashboard's log (its server stopped, so the page cannot show it).
    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        if message.name == "app" {
            switch message.body as? String {
            case "dashboard-log": NSWorkspace.shared.open(logFile)
            case "uninstall-start": uninstalling = true
            case "uninstall-failed": uninstalling = false; poll()
            case "uninstalled-keep": uninstalledHere(keep: true, trash: true)
            case "uninstalled-all": uninstalledHere(keep: false, trash: true)
            case "uninstall-quit": NSApp.terminate(nil)
            case "state-changed": poll()                  // a press in the window: the icon at once
            default: break
            }
            return
        }
        if message.body as? String == "quit" { NSApp.terminate(nil); return }
        if message.body as? String == "quit-asked" { quitAsked = true; NSApp.terminate(nil); return }   // the panel asked first
        if message.body as? String == "state-changed" { poll(); return }   // a press in the panel: the icon at once
        guard let asked = (message.body as? [String: Any])?["height"] as? Double else { return }
        let room = ((panelScreen ?? NSScreen.main)?.visibleFrame.height ?? 800) - 60
        placePanel(height: min(max(CGFloat(asked), 160), room))
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        // the dashboard's Events log or Actions log again: WebKit loads it into the open Logs window by its name
        // (no createWebViewWith then), which comes to the front
        if webView === logsWeb, action.sourceFrame.webView === web || action.sourceFrame.webView === panelWeb {
            logsWindow?.makeKeyAndOrderFront(nil)
        }
        // the panel: the dashboard, its Settings, Errors or a card open in the app's window, and the panel closes
        if webView === panelWeb, let url = action.request.url, url.host == "127.0.0.1", url.path != "/panel" {
            decisionHandler(.cancel)
            closePanel()
            leaveSetup { go in if go { self.showPage(url) } }
            return
        }
        // the dashboard stays in the window; a PR, a login page or a doc opens in the browser
        guard let url = action.request.url, url.host != "127.0.0.1", url.scheme != "about" else {
            decisionHandler(.allow); return
        }
        if webView === panelWeb { closePanel() }
        NSWorkspace.shared.open(url)
        decisionHandler(.cancel)
    }

    /// target=_blank and window.open: a PR, a login page or a doc opens in the browser; the app's own pages (the
    /// Logs window) in a window of the app, one of it: opened again, it shows the page asked for and comes to the front.
    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                 for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
        guard let url = action.request.url else { return nil }
        if webView === panelWeb {                         // from the panel: it closes, the app comes to the front
            closePanel()
            if url.host == "127.0.0.1" { NSApp.activate(ignoringOtherApps: true) }
        }
        guard url.host == "127.0.0.1", url.port == dashboard?.port else {
            NSWorkspace.shared.open(url)
            return nil
        }
        if let open = logsWindow, let view = logsWeb {
            view.load(action.request)
            open.makeKeyAndOrderFront(nil)
            return nil
        }
        let view = WKWebView(frame: .zero, configuration: configuration)   // WebKit loads the page into it
        view.navigationDelegate = self
        view.uiDelegate = self
        let logs = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1000, height: 760),
                            styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        logs.title = "\(bundleName) · Logs"
        logs.contentView = view
        logs.minSize = NSSize(width: 420, height: 320)
        logs.isReleasedWhenClosed = false
        logs.delegate = self
        logs.center()
        logs.setFrameAutosaveName("Logs")                // its size and place, remembered
        logs.makeKeyAndOrderFront(nil)
        logsWindow = logs
        logsWeb = view
        return view
    }

    /// Closing the Logs window closes only it: its page stops (no more asks every 3 s) and the next open makes a new one.
    func windowWillClose(_ notification: Notification) {
        guard let closing = notification.object as? NSWindow, closing === logsWindow else { return }
        logsWeb?.loadHTMLString("", baseURL: nil)
        logsWindow = nil
        logsWeb = nil
    }

    func webViewDidClose(_ webView: WKWebView) {         // the page's own window.close()
        if webView === logsWeb { logsWindow?.close() }
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        if webView === panelWeb { panelStarting(); return }   // the server is not up (yet): "Starting…", and again
        guard !retried else { return }                    // once: after that the 30 s poll starts it again
        retried = true
        dashboard = nil                                   // the server stopped: start it and come back
        startServer { self.show(hash: nil, activate: self.window.isKeyWindow) }
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { retried = false }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor () -> Void) {
        let alert = NSAlert()
        alert.messageText = message
        alert.beginSheetModal(for: window) { _ in completionHandler() }
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (Bool) -> Void) {
        let alert = NSAlert()
        alert.messageText = message
        alert.addButton(withTitle: "OK")
        alert.addButton(withTitle: "Cancel")
        alert.beginSheetModal(for: window) { answer in completionHandler(answer == .alertFirstButtonReturn) }
    }

    func webView(_ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (String?) -> Void) {
        let alert = NSAlert()
        alert.messageText = prompt
        let field = NSTextField(frame: NSRect(x: 0, y: 0, width: 300, height: 24))
        field.stringValue = defaultText ?? ""
        alert.accessoryView = field
        alert.addButton(withTitle: "OK")
        alert.addButton(withTitle: "Cancel")
        alert.window.initialFirstResponder = field
        alert.beginSheetModal(for: window) { answer in
            completionHandler(answer == .alertFirstButtonReturn ? field.stringValue : nil)
        }
    }

    // ---------- Uninstall PR Watch… ----------

    /// The dashboard's uninstall ran (the page says so before it shows the result): the login item goes, and so does
    /// "asked once" (a reinstall opens at login again); Keep my settings unticked, the app's own settings too.
    func uninstalledHere(keep: Bool, trash: Bool) {
        uninstalling = true
        uninstalled = true
        trashOnQuit = trash
        try? SMAppService.mainApp.unregister()
        UserDefaults.standard.removeObject(forKey: "loginItemAsked")
        if !keep, let id = Bundle.main.bundleIdentifier { UserDefaults.standard.removePersistentDomain(forName: id) }
        rebuildMenu()
    }

    /// An uninstall run from a browser or ./uninstall.sh (prwatch.py stop-running) sends SIGUSR1 (Keep my settings) or
    /// SIGUSR2 (everything goes) instead of stopping the app: it does its part as after its own dialog and quits, but
    /// stays in place (uninstall.sh may still run from inside it; it then says to drag the app to the Trash).
    func listenForUninstall() {
        for (number, keep) in [(SIGUSR1, true), (SIGUSR2, false)] {
            signal(number, SIG_IGN)
            let source = DispatchSource.makeSignalSource(signal: number, queue: .main)
            source.setEventHandler { [weak self] in
                self?.uninstalledHere(keep: keep, trash: false)
                NSApp.terminate(nil)
            }
            source.resume()
            uninstallSignals.append(source)
        }
    }

    /// The last step of an uninstall: the app moves itself to the Trash (a checkout's Desktop app is gone already).
    func applicationWillTerminate(_ notification: Notification) {
        guard trashOnQuit, checkoutHome == nil else { return }
        do {
            try FileManager.default.trashItem(at: Bundle.main.bundleURL, resultingItemURL: nil)
        } catch {
            let alert = NSAlert()
            alert.messageText = "Drag \(bundleName) to the Trash"
            alert.informativeText = "Everything else of it is removed; the app could not move itself (\(error.localizedDescription))."
            alert.runModal()
            NSWorkspace.shared.activateFileViewerSelecting([Bundle.main.bundleURL])
        }
    }

    @objc func showTour(_ sender: Any?) { leaveSetup { go in if go { self.show(hash: "tour", activate: true) } } }
    @objc func showUninstall(_ sender: Any?) { leaveSetup { go in if go { self.show(hash: "uninstall", activate: true) } } }

    // ---------- the menus ----------

    func buildMainMenu() {
        let main = NSMenu()
        func submenu(_ title: String, _ items: [NSMenuItem]) {
            let holder = NSMenuItem(title: title, action: nil, keyEquivalent: "")
            let menu = NSMenu(title: title)
            items.forEach(menu.addItem)
            holder.submenu = menu
            main.addItem(holder)
        }
        func item(_ title: String, _ action: Selector?, _ key: String, target: AnyObject? = nil) -> NSMenuItem {
            let entry = NSMenuItem(title: title, action: action, keyEquivalent: key)
            entry.target = target
            return entry
        }
        submenu(bundleName, [
            item("About \(bundleName)", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""),
            .separator(),
            item("Settings…", #selector(showSettings(_:)), ",", target: self),
            item("Take the Tour", #selector(showTour(_:)), "", target: self),
            .separator(),
            item("Hide \(bundleName)", #selector(NSApplication.hide(_:)), "h"),
            item("Quit \(bundleName) (stops watching)", #selector(NSApplication.terminate(_:)), "q"),
        ])
        submenu("Edit", [
            item("Undo", Selector(("undo:")), "z"),
            item("Redo", Selector(("redo:")), "Z"),
            .separator(),
            item("Cut", #selector(NSText.cut(_:)), "x"),
            item("Copy", #selector(NSText.copy(_:)), "c"),
            item("Paste", #selector(NSText.paste(_:)), "v"),
            item("Select All", #selector(NSText.selectAll(_:)), "a"),
        ])
        submenu("View", [item("Reload", #selector(reload(_:)), "r", target: self)])
        submenu("Window", [
            item("Dashboard", #selector(showDashboard(_:)), "0", target: self),
            item("Minimize", #selector(NSWindow.performMiniaturize(_:)), "m"),
            item("Close", #selector(NSWindow.performClose(_:)), "w"),
        ])
        NSApp.mainMenu = main
    }

    func rebuildMenu() {
        let count = summary?.yourTurn ?? 0
        let off = summary?.off == true
        let grey = summary == nil || summary?.paused == true || off || summary?.manual == true
        let badge: MenuBadge? = off ? .off : summary?.paused == true ? .paused : nil
        let icon = menuBarIcon(badge: badge, dot: summary?.critical == true, grey: grey)
        status.button?.image = icon
        // a coloured icon greys its own glyph, never its badge or dot: the button itself stays bright, its number greyed
        status.button?.appearsDisabled = grey && icon.isTemplate
        let number = count > 0 ? " \(count)" : ""
        if grey && !icon.isTemplate {
            status.button?.attributedTitle = NSAttributedString(string: number, attributes: [
                .foregroundColor: NSColor.secondaryLabelColor, .font: NSFont.menuBarFont(ofSize: 0)])
        } else {
            status.button?.title = number
        }
        NSApp.dockTile.badgeLabel = count > 0 ? "\(count)" : nil
        let line: String
        if let found = summary {
            line = !found.configured ? "Not set up yet"
                : off ? "Watcher off"
                : found.paused ? "Paused"
                : count == 0 ? "Nothing waits for you"
                : count == 1 ? "1 PR: your turn" : "\(count) PRs: your turn"
        } else {
            line = failure != nil ? "Dashboard did not start" : dashboard == nil ? "Starting…" : "Dashboard not answering"
        }
        let state = off ? "shut down" : summary?.paused == true ? "paused" : nil
        let said = state.map { $0 + (summary?.since.map { " since \($0)" } ?? "") } ?? line
        status.button?.toolTip = "\(bundleName): \(said)" + (summary?.manual == true && state == nil ? " · Manual" : "")
            + (summary?.critical == true ? " · a critical error: see Errors" : "")
        menu.removeAllItems()
        let head = NSMenuItem(title: line, action: nil, keyEquivalent: "")
        head.isEnabled = false
        menu.addItem(head)
        if let release = summary?.update {
            let update = NSMenuItem(title: "Update to \(release)…", action: #selector(showUpdate(_:)), keyEquivalent: "")
            update.target = self
            menu.addItem(update)
        }
        menu.addItem(.separator())
        let items: [(String, Selector, String)] = [
            ("Open Dashboard", #selector(showDashboard(_:)), "0"),
            (summary?.checking == true ? "Checking…" : "Check Now", #selector(checkNow(_:)), ""),
            off ? ("Power On", #selector(powerOn(_:)), "")
                : (summary?.paused == true ? "Resume" : "Pause", #selector(pauseOrResume(_:)), ""),
            ("Settings…", #selector(showSettings(_:)), ","),
            ("Take the Tour", #selector(showTour(_:)), ""),
        ]
        for (title, action, key) in items {
            let entry = NSMenuItem(title: title, action: action, keyEquivalent: key)
            entry.target = self
            entry.isEnabled = action == #selector(showDashboard(_:)) || action == #selector(showSettings(_:))
                || summary?.configured == true && !(off && action == #selector(checkNow(_:)))
            menu.addItem(entry)
        }
        menu.addItem(.separator())
        let login = NSMenuItem(title: "Open at Login", action: #selector(toggleLogin(_:)), keyEquivalent: "")
        login.target = self
        login.state = SMAppService.mainApp.status == .enabled ? .on : .off
        menu.addItem(login)
        let uninstall = NSMenuItem(title: "Uninstall \(bundleName)…", action: #selector(showUninstall(_:)), keyEquivalent: "")
        uninstall.target = self
        if !uninstalling { menu.addItem(uninstall) }
        menu.addItem(.separator())
        menu.addItem(NSMenuItem(title: "Quit \(bundleName) (stops watching)", action: #selector(NSApplication.terminate(_:)),
                                keyEquivalent: "q"))
    }

    @objc func showUpdate(_ sender: Any?) { leaveSetup { go in if go { self.show(hash: "update", activate: true) } } }

    @objc func checkNow(_ sender: Any?) {
        api("/api/action", post: ["action": "run"]) { data in
            let answer = data.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }
            self.poll()
            if let message = answer?["message"] as? String { self.status.button?.toolTip = "\(bundleName): \(message)" }
        }
        poll()
    }

    @objc func pauseOrResume(_ sender: Any?) {
        api("/api/action", post: ["action": summary?.paused == true ? "resume" : "pause"]) { _ in self.poll() }
    }

    @objc func powerOn(_ sender: Any?) {
        api("/api/action", post: ["action": "power-on"]) { _ in self.poll() }
    }

    @objc func toggleLogin(_ sender: Any?) {
        let way = SMAppService.mainApp.status == .enabled ? "off" : "on"
        var done = true
        if way == "off" {
            do { try SMAppService.mainApp.unregister() }
            catch { loginFailed(way, error); done = false }
        } else {
            done = registerLogin()
        }
        if !done {                                        // pressed: said at once, not only in Errors
            let alert = NSAlert()
            alert.messageText = "Open at Login could not be turned \(way)"
            alert.informativeText = "Turn \(bundleName) \(way) in System Settings → General → Login Items."
            alert.addButton(withTitle: "Open Login Items")
            alert.addButton(withTitle: "OK")
            NSApp.activate(ignoringOtherApps: true)
            if alert.runModal() == .alertFirstButtonReturn { SMAppService.openSystemSettingsLoginItems() }
        }
        rebuildMenu()
    }

    /// Open at Login on; a refusal (or one that waits for your approval in System Settings) goes to Errors.
    @discardableResult
    func registerLogin() -> Bool {
        do { try SMAppService.mainApp.register() }
        catch { loginFailed("on", error); return false }
        if SMAppService.mainApp.status == .requiresApproval {
            loginFailed("on", "it waits for your approval in System Settings")
            return false
        }
        return true
    }

    func loginFailed(_ way: String, _ error: Any) {
        report("warning", "Open at Login could not be turned \(way)", detail: "\(error)",
               hint: "Turn \(bundleName) \(way) in System Settings → General → Login Items.")
    }

    /// A failure of the app's own goes to the dashboard's Errors panel (prwatch.py report), as the scripts' do,
    /// and to its log.
    func report(_ severity: String, _ message: String, detail: String, hint: String) {
        log?.write(Data("\(message): \(detail)\n".utf8))
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("pr-watch-report-\(UUID().uuidString)")
        try? detail.write(to: file, atomically: true, encoding: .utf8)
        let task = Process()
        task.executableURL = URL(fileURLWithPath: python)
        task.arguments = [home + "/bin/prwatch.py", "report", "desktop app", severity, message, hint, file.path]
        task.environment = environment()
        task.currentDirectoryURL = URL(fileURLWithPath: home)
        task.standardOutput = FileHandle.nullDevice
        task.standardError = log ?? FileHandle.nullDevice
        task.terminationHandler = { _ in try? FileManager.default.removeItem(at: file) }
        if (try? task.run()) == nil { try? FileManager.default.removeItem(at: file) }
    }

    // ---------- notifications ----------

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void) {
        done([.banner, .list, .sound])
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler done: @escaping () -> Void) {
        let link = response.notification.request.content.userInfo["url"] as? String
        Task { @MainActor in
            if let link = link, let url = URL(string: link) { NSWorkspace.shared.open(url) }   // the PR
            else { self.showDashboard(nil) }
            done()
        }
    }
}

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
