// The dashboard's event stream (GET /api/stream, Server-Sent Events; dashboard/stream.py) for the menu-bar icon: it
// hears a change the moment it happens, in place of reading /api/summary every 30 s and watching a file every 2 s.
// While it is down (the server restarts, the Mac slept) the app reads every 30 s again; it connects again by itself.
import Foundation

@MainActor
final class EventStream: NSObject, URLSessionDataDelegate {
    static let again: TimeInterval = 5                    // a dropped stream connects again this soon
    static let silence: TimeInterval = 60                 // no line for this long (the server sends one every 15 s): gone
    let address: () -> URL?                               // the dashboard's /api/stream?t=…, nil while it has none
    let heard: (String) -> Void                           // an event's kind; "open" as it connects
    private(set) var connected = false
    private var task: URLSessionDataTask?
    private var session: URLSession?
    private var pending = Data()

    init(address: @escaping () -> URL?, heard: @escaping (String) -> Void) {
        self.address = address
        self.heard = heard
    }

    func start() {
        guard task == nil else { return }
        guard let url = address() else { retry(); return }
        var request = URLRequest(url: url, timeoutInterval: Self.silence)
        request.setValue("text/event-stream", forHTTPHeaderField: "Accept")
        let session = URLSession(configuration: .ephemeral, delegate: self, delegateQueue: .main)
        self.session = session
        pending = Data()
        task = session.dataTask(with: request)
        task?.resume()
    }

    func retry() {
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.again) { [weak self] in self?.start() }
    }

    /// The events in `text`, each a block of lines ended by an empty line; only their "data:" JSON's kind matters.
    static func kinds(in text: String) -> [String] {
        text.components(separatedBy: "\n\n").compactMap { block in
            guard let line = block.split(separator: "\n").first(where: { $0.hasPrefix("data: ") }),
                  let data = line.dropFirst(6).data(using: .utf8),
                  let event = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return nil }
            return event["kind"] as? String
        }
    }

    nonisolated func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
                                completionHandler: @escaping (URLSession.ResponseDisposition) -> Void) {
        let ok = (response as? HTTPURLResponse)?.statusCode == 200
        completionHandler(ok ? .allow : .cancel)
        if ok { MainActor.assumeIsolated { connected = true; heard("open") } }
    }

    nonisolated func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        MainActor.assumeIsolated {
            pending.append(data)
            guard let text = String(data: pending, encoding: .utf8), let end = text.range(of: "\n\n", options: .backwards)
            else { return }
            pending = Data(text[end.upperBound...].utf8)    // a block not ended yet waits for its next part
            Self.kinds(in: String(text[..<end.lowerBound])).forEach(heard)
        }
    }

    nonisolated func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        MainActor.assumeIsolated {
            let was = connected                           // a try that found no server is no news: the 30 s read is
            connected = false                             // the app's own look (it starts the server after two misses)
            self.task = nil
            self.session?.finishTasksAndInvalidate()      // a session holds its delegate until it is let go
            self.session = nil
            if was { heard("drop") }
            retry()
        }
    }
}
