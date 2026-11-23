// What the hooks ask of the program: one example ask for each of the eight words, and the keys of the answer the hooks
// read for the Jira probe. Two tests hold it. tests/program.test.ts: the asks the hooks make have these keys. The Rust crate
// (tests/binary.rs and src/tests/jirasync.rs): the program's own words take these asks. Change a word's ask in the
// hooks, in the program and here together.
export default {
  "probe": { "ask": null },
  "board": { "ask": { "key": "ABC-100", "seen": null, "planned": { "ABC-100": ["Read"] }, "fresh": false, "wait_ms": 30000 } },
  "jira": { "ask": { "key": "ABC-100", "seen": { "ABC-100": "2026-11-05T12:00:00+0000" }, "fresh": false } },
  "jira-probe": {
    "ask": { "card": { "tickets": [{ "key": "ABC-100", "rel": "story", "updated": "2026-11-05T12:00:00+0000" }] }, "stamps": null, "kept": null, "tried": null },
    "answer": ["changed", "ok", "own", "seen", "sync"]
  },
  "moves": { "ask": { "known": null, "card": { "ok": true, "story": "ABC-100", "new": 0, "events": [], "tickets": [] } } },
  "pace": { "ask": { "pace": null, "read": null, "changed": false } },
  "name": { "ask": { "names": { "own": "INV-7-invoices", "due": "", "repo": "invoices", "keys": { "ABC-100": "INV-7-invoices" } }, "prompt": "/ticket-workflow start abc-100", "source": null } },
  "peer": {
    "ask": {
      "sessions": [{ "name": "platform-chat", "sessionId": "s-platform", "socket": "/run/s/102.sock" }],
      "talks": [{ "key": "s-platform", "last": "out" }],
      "received": { "kind": "peer", "text": "<cross-session-message from=\"uds:/run/s/102.sock\" from-name=\"platform-chat\">on it</cross-session-message>" },
      "sent": null
    }
  }
}
