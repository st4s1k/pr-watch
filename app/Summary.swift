// What the menu bar shows, as the dashboard's server says it (GET /api/summary, dashboard/server.py): the icon's
// count (your turn, and what needs your call on My PRs), its badges and tooltip, and the PR menu's check interval.

/// The server's answer; a field an older server leaves out is optional.
struct Summary: Decodable {
    let configured: Bool
    let yourTurn: Int
    let needsYou: Int?                     // what waits for your call on My PRs (bin/needsyou.py)
    let off: Bool?                         // Shut down on the dashboard
    let running: [String]?                 // the review passes this Mac runs ("api #209"): Quit names them first
    let manual: Bool?                      // Manual: only Check now checks (the icon greys)
    let paused: Bool?                      // paused, no network: GitHub or Claude out of reach (the icon greys)
    let critical: Bool?                    // an open critical error (a red dot on the icon)
    let since: String?                     // shut down since ("21:50"), for the icon's tooltip
    let checking: Bool
    let update: String?
    let interval: Int?                     // the check interval in seconds (0: Manual), and its presets: the PR menu
    let presets: [IntervalPreset]?
}
