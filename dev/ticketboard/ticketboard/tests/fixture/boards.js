// Written by the program's test (UPDATE_FIXTURE=1 cargo test answer): its answers in the made-up worlds of scenarios.json.
export default {
 "ABC-110's exports gone": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98",
    "feature/ABC-111"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "884e7aecfb437b68e3aa086ac13740c68cc10f0551f45ecbc823a3e4e284534a",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "ABC-110's exports gone, ABC-110": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98",
    "feature/ABC-111"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "386206eddc1c69351da93779a1f42b2815a01f0650f8b5060e55590797b46946",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "ABC-110 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-110 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "GitHub does not answer for a key": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "3ab927d04f8d3b012ec831d1b397a60efe1020364f9fe685347beaca0a8368a4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "GitHub does not answer for a key, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "e779e2e834dd3ee9ea6da2ee2541d660cc833a20b2327103d62895065184743c",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a PR merged": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 12,
    "now": 1,
    "segments": [
     {
      "steps": 6,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "merged",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [
     {
      "key": "https://github.example/acme/acme-platform/pull/353",
      "line": "PR #353 in acme-platform (ABC-101: Add optional revision to InvoiceIssued) is merged into main. ABC-103 waited for it."
     }
    ],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "43b847e21127c73b12e7bedccc1f54d3f9776f76dcfd12d6019cc7c144b706e1",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": null,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": ""
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 12/18 · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "merged",
     "current": false,
     "done": 6,
     "drafted": false,
     "group": "merged",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "MERGED",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "MERGED",
       "status": "merged",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "merged · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "#353 merged ",
       "name": "Merged",
       "state": "done"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a PR with a new head": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": [
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 9bc0d3e stale-main green",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): stale-main on 9bc0d3e: green",
      "quiet": true
     }
    ],
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "aeaad7e406dd2d4b4676a2c191761c2cf10df7833622b4a3e209b3e42c7d4b1d",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a branch with no ticket key": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "642cf3b3d68dc20a0bcdd81016c0b2dc18737eb9f6d87d81f02eb589a470d9f3",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
  },
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "a closed story's branch": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "3e84de81e3e19d004012ad36ba0de4d1699af50ada905c710aaa623c0e63dcdb",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [
      "feature/ABC-130-fix"
     ],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a closed story's branch, ABC-110": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 12
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-111": "INV-8-invoices",
     "ABC-112": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-8-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "2 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "82d2886c508625053eb9544c4a6a0c8f7a702ba5e182d48c28b0501bbe27cd81",
   "slack": [],
   "stack": [],
   "status": "ABC-110 · 0/12",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [
      "feature/ABC-130-fix"
     ],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-8",
    "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
    "key": "ABC-110",
    "kind": "story",
    "title": "Credit Notes Name the Invoice They Correct",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-111",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-111",
     "key": "ABC-111",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Credit note reference",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-112",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-112",
     "key": "ABC-112",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a key in two repos": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 15,
    "now": 2,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 8,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 24
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152",
     "https://github.example/acme/acme-platform/pull/360"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "d111df55bdd07d396264ac7996bd3aaf7f94481246a46d1ef3cbd0b9ef643dec",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102@platform",
       "key": "ABC-102",
       "mine": true,
       "number": 360,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-platform/pull/360"
      }
     ],
     "repo": "acme-platform"
    }
   ],
   "status": "ABC-100 · 15/24 · 101 approved · 102 CI running · 102 platform CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "invoices",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": false,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102@platform",
     "key": "ABC-102",
     "next": "Wait for CI on PR #360, then for its review",
     "now": 1,
     "part": "platform",
     "pr": {
      "number": 360,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/360"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "main",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 running",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 360,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Schema half",
       "todo": "Wait for CI on PR #360, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-platform/pull/360"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "CI running · PR #360",
     "steps": [
      {
       "fact": "feature/ABC-102 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #360 into main · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a key with no story": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "0b1290fc964880cb2b5144b7335b5ceeb165cc4cb908f41b9e053ef2aec953c3",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "ABC-999 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-999 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "moves": null,
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a linked PR merged and deployed": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "3ab927d04f8d3b012ec831d1b397a60efe1020364f9fe685347beaca0a8368a4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/950",
       "state": "deployed",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a linked PR merged and deployed, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "e779e2e834dd3ee9ea6da2ee2541d660cc833a20b2327103d62895065184743c",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/950",
       "state": "deployed",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [
   "ABC-200's PR #44 in acme-ledger (Show the revision on the ledger page) is merged into main, and its deploy run on main ended green. ABC-100 links ABC-200 as \"relates to\"."
  ],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a linked ticket moved to Done": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "3ab927d04f8d3b012ec831d1b397a60efe1020364f9fe685347beaca0a8368a4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    },
    {
     "at": "Oct 7",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "status: In QA → Done",
     "who": "qa.one"
    }
   ],
   "new": 6,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "Done",
     "summary": "Publish revision",
     "updated": "2026-10-07T10:00:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": true,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "Done",
     "summary": "Consumer of the revision",
     "updated": "2026-10-07T10:00:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a linked ticket moved to Done, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "e779e2e834dd3ee9ea6da2ee2541d660cc833a20b2327103d62895065184743c",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    },
    {
     "at": "Oct 7",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "status: In QA → Done",
     "who": "qa.one"
    }
   ],
   "new": 6,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "Done",
     "summary": "Publish revision",
     "updated": "2026-10-07T10:00:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": true,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "Done",
     "summary": "Consumer of the revision",
     "updated": "2026-10-07T10:00:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [
   "ABC-200 (Consumer of the revision) moved from In QA to Done, by qa.one. ABC-100 links ABC-200 as \"relates to\"."
  ],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a new ticket": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "642cf3b3d68dc20a0bcdd81016c0b2dc18737eb9f6d87d81f02eb589a470d9f3",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
  },
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "a new ticket, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 18
   },
   "branch": "main",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 3,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "4 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "dc26d91c59b0f1796d8f1d07f422508caea206bd84ef3452def880d64cbd7255",
   "slack": [],
   "stack": [],
   "status": "ABC-100 · 0/18",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "a new ticket, ABC-100, planned Architecture": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 18
   },
   "branch": "main",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 3,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Survey the repo",
   "no_story": [],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "4 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "skipped",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "checked",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "eb52df84886548062efe598198bf80dce0c4302e15f3e8abb41a253ab198e4c6",
   "slack": [],
   "stack": [],
   "status": "ABC-100 · 0/18",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "a new ticket, steps a session was seen doing": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 18
   },
   "branch": "main",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 3,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Survey the repo",
   "no_story": [],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "4 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "skipped",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "checked",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "eb52df84886548062efe598198bf80dce0c4302e15f3e8abb41a253ab198e4c6",
   "slack": [],
   "stack": [],
   "status": "ABC-100 · 0/18",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "a repo beside": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "87b1f37c6114342d01b0c8d7b64e9f493bd94bf9e8152668b6387e7d7aa0827f",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a repo beside, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "814b880541d3a35d995e765f2a1be6ef567f1f9f1c90f531b3abb6754e121641",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a repo beside, ABC-102": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "814b880541d3a35d995e765f2a1be6ef567f1f9f1c90f531b3abb6754e121641",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a repo beside, ABC-110": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 12
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-111": "INV-8-invoices",
     "ABC-112": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-8-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "2 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "6b7f1beeaa80b6cca60b28f50e45ff8b5058c0b6a8ae9db39562c8aceb4cfb30",
   "slack": [],
   "stack": [],
   "status": "ABC-110 · 0/12",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-8",
    "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
    "key": "ABC-110",
    "kind": "story",
    "title": "Credit Notes Name the Invoice They Correct",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-111",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-111",
     "key": "ABC-111",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Credit note reference",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-112",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-112",
     "key": "ABC-112",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a repo beside, no number in the title": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "ABC-100-invoices",
    "keys": {
     "ABC-100": "ABC-100-invoices",
     "ABC-101": "ABC-100-invoices",
     "ABC-102": "ABC-100-invoices",
     "ABC-103": "ABC-100-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "ABC-100-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "92502a8e29926417bfd5075c3a515e8d3b6ba7075b28a2cbda5ba40e6ae540cb",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a repo beside, no number in the title, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "ABC-100-invoices",
    "keys": {
     "ABC-100": "ABC-100-invoices",
     "ABC-101": "ABC-100-invoices",
     "ABC-102": "ABC-100-invoices",
     "ABC-103": "ABC-100-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "ABC-100-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "62a59266306554420082fdfa82408aa528e784f656330aec957a8d6f60f4e65a",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a required check green again": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": [
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 1edced6 stale-main green",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): stale-main on 1edced6: green",
      "quiet": true
     },
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 1edced6 test green",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): test on 1edced6: green",
      "quiet": true
     }
    ],
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "6e5eb01573fcea188a6462a34f389bc48aa275d5b55c83ed20e5139a294c341a",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 2 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a required check red": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "CI failed",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 0,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": [
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 1edced6 stale-main green",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): stale-main on 1edced6: green",
      "quiet": true
     },
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 1edced6 test red",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): test on 1edced6: red (https://github.example/acme/acme-invoices/actions/runs/7/job/9)"
     }
    ],
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Fix CI on PR #152 (test) (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "82137d2e39fe89eb78e4ccc1259abc9342b672602cc7f6c83c78233c50400c82",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI failed · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI failed",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Fix CI on PR #152 (test)",
     "now": 0,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running, 1 failed (test) · 1 optional check failed",
       "ci_failed": [
        "test"
       ],
       "ci_optional": 1,
       "ci_state": "failed",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI failed",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Fix CI on PR #152 (test)",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI failed · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI failed",
       "name": "Hand over",
       "state": "failed"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a required check red, a PR merged": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "CI failed",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 12,
    "now": 0,
    "segments": [
     {
      "steps": 6,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "merged",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": [
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 1edced6 stale-main green",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): stale-main on 1edced6: green",
      "quiet": true
     },
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 1edced6 test red",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): test on 1edced6: red (https://github.example/acme/acme-invoices/actions/runs/7/job/9)"
     }
    ],
    "comments": [],
    "merged": [
     {
      "key": "https://github.example/acme/acme-platform/pull/353",
      "line": "PR #353 in acme-platform (ABC-101: Add optional revision to InvoiceIssued) is merged into main. ABC-103 waited for it."
     }
    ],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Fix CI on PR #152 (test) (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "6d9f11ae1fee4d6fdf1434223c362cc06bc8c6f0a7e641661591e0c6f88035c7",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": null,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": ""
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 12/18 · 102 CI failed · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "merged",
     "current": false,
     "done": 6,
     "drafted": false,
     "group": "merged",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "MERGED",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "MERGED",
       "status": "merged",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "merged · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "#353 merged ",
       "name": "Merged",
       "state": "done"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI failed",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Fix CI on PR #152 (test)",
     "now": 0,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running, 1 failed (test) · 1 optional check failed",
       "ci_failed": [
        "test"
       ],
       "ci_optional": 1,
       "ci_state": "failed",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI failed",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Fix CI on PR #152 (test)",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI failed · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI failed",
       "name": "Hand over",
       "state": "failed"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session cleared as ABC-100, a thread": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "1 comment",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-cleared"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [
     {
      "key": "C1",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
     }
    ],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Answer 1 comment on PR #152 (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 500,
     "name": "ABC-100",
     "pid": 107,
     "repo": "acme-invoices",
     "sessionId": "s-own",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "d002575591a49dcf69974823daa370880b9beefacb06a937ed312e8597337da4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "ABC-100"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "1 comment",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Answer 1 comment on PR #152",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "1 comment",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Answer 1 comment on PR #152",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "1 comment · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session cleared as ABC-100, a thread, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "1 comment",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-cleared"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [
     {
      "key": "C1",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
     }
    ],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Answer 1 comment on PR #152 (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 500,
     "name": "ABC-100",
     "pid": 107,
     "repo": "acme-invoices",
     "sessionId": "s-own",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "ac1f92aa0c9e18d5684644ba892d5a83c5fad417864a2fffdd100a2f8bc3d4e1",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "ABC-100"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "1 comment",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Answer 1 comment on PR #152",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "1 comment",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Answer 1 comment on PR #152",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "1 comment · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session cleared as INV-8, a repo beside": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "INV-8-invoices",
    "sessionId": "s-cleared"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 500,
     "name": "ABC-100",
     "pid": 107,
     "repo": "acme-invoices",
     "sessionId": "s-own",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "0b07c5e6a20b6fa44b490587514d494147d5d73bef79168cf324c04fd1439585",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "ABC-100"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session cleared as INV-8, a repo beside, ABC-110": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 12
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "INV-8-invoices",
    "sessionId": "s-cleared"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-111": "INV-8-invoices",
     "ABC-112": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-8-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "2 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 500,
     "name": "ABC-100",
     "pid": 107,
     "repo": "acme-invoices",
     "sessionId": "s-own",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "396fe3d716f11a37e26d18788c21b51aa0dea6966572d59dd5625c970129ef20",
   "slack": [],
   "stack": [],
   "status": "ABC-110 · 0/12",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "ABC-100"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-8",
    "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
    "key": "ABC-110",
    "kind": "story",
    "title": "Credit Notes Name the Invoice They Correct",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-111",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-111",
     "key": "ABC-111",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Credit note reference",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-112",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-112",
     "key": "ABC-112",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session cleared, a thread": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "1 comment",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "INV-7-invoices",
    "sessionId": "s-cleared"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [
     {
      "key": "C1",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
     }
    ],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Answer 1 comment on PR #152 (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 500,
     "name": "ABC-100",
     "pid": 107,
     "repo": "acme-invoices",
     "sessionId": "s-own",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "6c6ceb151178ee8e2f30e2f09d3671876941ded6e65c0f3c588358ce7d2dc7ca",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "ABC-100"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "1 comment",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Answer 1 comment on PR #152",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "1 comment",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Answer 1 comment on PR #152",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "1 comment · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session named ABC-130, a repo beside": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-130",
    "sessionId": "s-own"
   },
   "names": {
    "due": "ABC-130-invoices",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "a2d2cd6ae96bd39f513c5f99e40ef1a1a7d503493abef6f7df1624709ab9fb9e",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session named INV-7, a repo beside": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 6,
    "now": 2,
    "segments": [
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "INV-7",
    "sessionId": "s-own"
   },
   "names": {
    "due": "INV-7-invoices",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "02d3cfe5f8abc2c49b24af2a574a60ec668306fa5fd87f054410f42b6b505169",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "no branch",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "running",
     "has_branch": false,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "platform PR: optional revision (integer, minimum 0) on InvoiceIssued.json + CHANGELOG entry",
     "now": 1,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": null,
     "state": "no branch",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "now"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a session named INV-8 on main, a repo beside": {
  "board": {
   "me": {
    "name": "INV-8",
    "sessionId": "s-own"
   },
   "names": {
    "due": "INV-8-invoices",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "833edc316c10d86d992355ca6a0fa9cc63dba6bb9fa6ba89deda3cd4c3d15920",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
  },
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "a thread": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "1 comment",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [
     {
      "key": "C1",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
     }
    ],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Answer 1 comment on PR #152 (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "c1466dddce707c55b9029a7eb7fd51065cdc5c2ecf22b61c4186b330512d869d",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "1 comment",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Answer 1 comment on PR #152",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "1 comment",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Answer 1 comment on PR #152",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "1 comment · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "a thread, session named plan-ABC-100-invoices": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "1 comment",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "plan-ABC-100-invoices",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": null,
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Answer 1 comment on PR #152 (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "a2b06f09d189c2a35f88f689e3e0158cf775c92ddd3be4d03618bddc85365fdf",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "1 comment",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Answer 1 comment on PR #152",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "1 comment",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Answer 1 comment on PR #152",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "1 comment · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "an acceptance table": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2",
      "mark": "◐",
      "need": "",
      "state": "running",
      "tone": "blue",
      "what": "in ABC-102 (#152), CI running"
     },
     {
      "acs": "AC 1",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 3",
      "mark": "○",
      "need": "",
      "state": "untested",
      "tone": "amber",
      "what": "no test named yet (ABC-103)"
     },
     {
      "acs": "AC 4",
      "mark": "·",
      "need": "",
      "state": "ignored",
      "tone": "dim",
      "what": "ignored: Phase 2"
     }
    ],
    "met": 0,
    "table": true,
    "total": 3
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "548e6ac97e7fd3609dda05aae93933a7641f97ff590df9f7a29d22a1e0736d7b",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "an export of ABC-500 saved": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices",
     "ABC-500": "ABC-500-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "c60c37dfae5129303371faa747b3c141f3b46a66cf9da7ec4d629fc12b4d471c",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-500",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "Late fees"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "an export of ABC-500 saved, ABC-500": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 6
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices",
     "ABC-500": "ABC-500-invoices"
    },
    "own": "ABC-500-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "1 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "6973d7c7f4067bdca89770873216a8791ddd098a63ffab8a4ab5874f92adb1e2",
   "slack": [],
   "stack": [],
   "status": "ABC-500 · 0/6",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-500",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "Late fees"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "",
    "folder": "/fixture/tickets/acme-invoices/ABC-500",
    "key": "ABC-500",
    "kind": "story",
    "title": "Late fees",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-500",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-500",
     "key": "ABC-500",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Late fees",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-500",
   "tickets": [],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "away": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "ok": false,
   "sig": "0d00bd131d9fcf5117047ec5e4b6556668ba2fd058c8dba1e5a1f870f436c23c",
   "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
  },
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "away": true,
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-architecture",
     "ABC-101": "INV-7-architecture",
     "ABC-102": "INV-7-architecture",
     "ABC-103": "INV-7-architecture",
     "ABC-110": "INV-8-architecture",
     "ABC-130": "ABC-130-architecture",
     "ABC-140": "INV-9-architecture"
    },
    "own": "INV-7-architecture",
    "repo": "architecture"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "architecture",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "f37b465027c862e5e11fc2f30f63761c4692190664b950070e880a81e62a2699",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, ABC-110": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "away": true,
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 12
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-architecture",
     "ABC-110": "INV-8-architecture",
     "ABC-111": "INV-8-architecture",
     "ABC-112": "INV-8-architecture",
     "ABC-130": "ABC-130-architecture",
     "ABC-140": "INV-9-architecture"
    },
    "own": "INV-8-architecture",
    "repo": "architecture"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "2 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "architecture",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "f12af521088589f64739a7aadd7264e0d0682528c3e21c9895cd6e8a07d03273",
   "slack": [],
   "stack": [],
   "status": "ABC-110 · 0/12",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-8",
    "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
    "key": "ABC-110",
    "kind": "story",
    "title": "Credit Notes Name the Invoice They Correct",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-111",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-111",
     "key": "ABC-111",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Credit note reference",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-112",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-112",
     "key": "ABC-112",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, ABC-140": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "away": true,
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 6
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-architecture",
     "ABC-110": "INV-8-architecture",
     "ABC-130": "ABC-130-architecture",
     "ABC-140": "INV-9-architecture"
    },
    "own": "INV-9-architecture",
    "repo": "architecture"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "1 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "architecture",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "96ec010a53cb63ffd81815c3de2ec6fbb97427dd21a9d8293cf800f1b4705598",
   "slack": [],
   "stack": [],
   "status": "ABC-140 · 0/6",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-9",
    "folder": "/fixture/tickets/acme-invoices/ABC-140",
    "key": "ABC-140",
    "kind": "story",
    "title": "Refund Notes Carry Their Reason",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-140",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-140",
     "key": "ABC-140",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "INV-9: Refund Notes Carry Their Reason",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-140",
   "tickets": [],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, ABC-500": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "ok": false,
   "sig": "65b89a8db7c75f475d8d66321b99bc40c1e6867958ff2a99ed492f5d0f9c9da3",
   "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, PR merged": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "ok": false,
   "sig": "0d00bd131d9fcf5117047ec5e4b6556668ba2fd058c8dba1e5a1f870f436c23c",
   "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
  },
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, PR merged, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [],
   "away": true,
   "bar": {
    "done": 12,
    "now": 1,
    "segments": [
     {
      "steps": 6,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "merged",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-architecture",
     "ABC-101": "INV-7-architecture",
     "ABC-102": "INV-7-architecture",
     "ABC-103": "INV-7-architecture",
     "ABC-110": "INV-8-architecture",
     "ABC-130": "ABC-130-architecture",
     "ABC-140": "INV-9-architecture"
    },
    "own": "INV-7-architecture",
    "repo": "architecture"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [
     {
      "key": "https://github.example/acme/acme-platform/pull/353",
      "line": "PR #353 in acme-platform (ABC-101: Add optional revision to InvoiceIssued) is merged into main. ABC-103 waited for it."
     }
    ],
    "open": [
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "architecture",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "4883a98a4afccc40fd60696e4c852abddb6581766cdad97b5dcb50ad10599ae6",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": null,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": ""
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 12/18 · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "merged",
     "current": false,
     "done": 6,
     "drafted": false,
     "group": "merged",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "MERGED",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "MERGED",
       "status": "merged",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "merged · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "#353 merged ",
       "name": "Merged",
       "state": "done"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, a thread": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "ok": false,
   "sig": "0d00bd131d9fcf5117047ec5e4b6556668ba2fd058c8dba1e5a1f870f436c23c",
   "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
  },
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, a thread, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "1 comment",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "away": true,
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-architecture",
     "ABC-101": "INV-7-architecture",
     "ABC-102": "INV-7-architecture",
     "ABC-103": "INV-7-architecture",
     "ABC-110": "INV-8-architecture",
     "ABC-130": "ABC-130-architecture",
     "ABC-140": "INV-9-architecture"
    },
    "own": "INV-7-architecture",
    "repo": "architecture"
   },
   "news": {
    "ci": null,
    "comments": [
     {
      "key": "C1",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
     }
    ],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Answer 1 comment on PR #152 (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "architecture",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "f67ab8bf9b02ac3db4d956eb6c156a31abaeb0e5af13719dd2327f32b2963470",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "1 comment",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Answer 1 comment on PR #152",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "1 comment",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Answer 1 comment on PR #152",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "1 comment · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "away, no repo beside": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "ok": false,
   "sig": "4eda7b912e6362bd6d4245eee96bfb7b1bd0c213c8b16934bb721834de3258e7",
   "why": "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
  },
  "moves": [],
  "probe": {
   "away": true,
   "key": null,
   "service": "acme-architecture"
  }
 },
 "changes asked on a PR": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [],
   "attention": [
    {
     "key": "ABC-102",
     "number": 152,
     "status": "CI failed",
     "url": "https://github.example/acme/acme-invoices/pull/152"
    }
   ],
   "bar": {
    "done": 11,
    "now": 0,
    "segments": [
     {
      "steps": 4,
      "tone": "red"
     },
     {
      "steps": 7,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "needs you",
     "tone": "red"
    },
    {
     "count": 2,
     "label": "waiting",
     "tone": "amber"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": [
     {
      "key": "https://github.example/acme/acme-invoices/pull/152 637f1c8 build red",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): build on 637f1c8: red"
     }
    ],
    "comments": [
     {
      "key": "T1",
      "line": "PR #152 in acme-invoices (ABC-102: Publish revision from invoices.revision): review thread by rev.one on src/A.kt:3: \"Why null?\" (thread C1, https://github.example/c1)"
     }
    ],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Fix CI on PR #152 (build) (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "f143c61c84fa9a903be3fe057dcd358881b6c5f05309cd99efff7df0f3e35ad4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 in review · 102 CI failed · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "in review",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "waiting",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Get PR #353 reviewed",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "in review",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Get PR #353 reviewed",
       "tone": "amber",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "in review · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "amber",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI failed",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "needs you",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Fix CI on PR #152 (build)",
     "now": 0,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 1,
       "ci": "CI 402668: 1 running, 1 failed (build)",
       "ci_failed": [
        "build"
       ],
       "ci_optional": 0,
       "ci_state": "failed",
       "comments": 1,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI failed",
       "threads": 1,
       "title": "Publish revision from invoices.revision",
       "todo": "Fix CI on PR #152 (build)",
       "tone": "red",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI failed · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI failed",
       "name": "Hand over",
       "state": "failed"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "red",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "jira is read apart": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "3ab927d04f8d3b012ec831d1b397a60efe1020364f9fe685347beaca0a8368a4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "jira is read apart, ABC-100": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "e779e2e834dd3ee9ea6da2ee2541d660cc833a20b2327103d62895065184743c",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": null,
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "jira is read apart, ABC-102": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "e779e2e834dd3ee9ea6da2ee2541d660cc833a20b2327103d62895065184743c",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "moves": null,
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "jira is read apart, ABC-110": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 12
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-111": "INV-8-invoices",
     "ABC-112": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-8-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "2 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "6b7f1beeaa80b6cca60b28f50e45ff8b5058c0b6a8ae9db39562c8aceb4cfb30",
   "slack": [],
   "stack": [],
   "status": "ABC-110 · 0/12",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-8",
    "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
    "key": "ABC-110",
    "kind": "story",
    "title": "Credit Notes Name the Invoice They Correct",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-111",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-111",
     "key": "ABC-111",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Credit note reference",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-112",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-112",
     "key": "ABC-112",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
  "moves": null,
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "jira is read apart, ABC-140": {
  "board": {
   "acceptance": {
    "groups": [],
    "met": 0,
    "total": 0
   },
   "approved": [],
   "attention": [],
   "bar": {
    "done": 0,
    "now": 0,
    "segments": [],
    "total": 6
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": ""
   },
   "checks": [],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "to do",
     "tone": "dim"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-9-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": []
   },
   "next": "Check the architecture",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": true,
   "planning": {
    "done": false,
    "steps": [
     {
      "fact": "1 XML exports, synced 1970-01-01 03:16",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "only when the ticket is not obvious",
      "name": "Brief",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "todo"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "todo"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "todo"
     },
     {
      "fact": "not written yet",
      "name": "WORK.md",
      "state": "todo"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": false
    }
   ],
   "sig": "8dea47f97f004d36d569ed727ecb75fc9c6c96f6ec5e233ca8f0b3191b798878",
   "slack": [],
   "stack": [],
   "status": "ABC-140 · 0/6",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": true,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-9",
    "folder": "/fixture/tickets/acme-invoices/ABC-140",
    "key": "ABC-140",
    "kind": "story",
    "title": "Refund Notes Carry Their Reason",
    "work": ""
   },
   "subtasks": [
    {
     "acs": [],
     "active": false,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-140",
     "brief": "",
     "current": false,
     "done": 0,
     "drafted": false,
     "group": "to do",
     "has_branch": false,
     "id": "ABC-140",
     "key": "ABC-140",
     "next": "",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "to do",
     "steps": [
      {
       "fact": "no branch yet",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Code",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "INV-9: Refund Notes Carry Their Reason",
     "tone": "dim",
     "version": "",
     "waits": "",
     "where": ""
    }
   ],
   "waits": ""
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-140",
   "tickets": [],
   "why": ""
  },
  "moves": null,
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "jira is read apart, ABC-500": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "333375c3c9cc653f393d9bcb6fef96a4eef3da9a955d15488e3963a141a8843d",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "moves": null,
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "no CI running": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 12,
    "now": 0,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 7,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 2,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Get PR #152 reviewed (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "9e327e1a11d1998297b5d44c9ec26257f084caad85bc051ab5940cf7fc608c27",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 12/18 · 101 approved · 102 in review · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "in review",
     "current": true,
     "done": 5,
     "drafted": false,
     "group": "waiting",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Get PR #152 reviewed",
     "now": 0,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI: 1 passed · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "in review",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Get PR #152 reviewed",
       "tone": "amber",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "in review · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "amber",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "no Jira login": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "3ab927d04f8d3b012ec831d1b397a60efe1020364f9fe685347beaca0a8368a4",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [],
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "No Jira credentials."
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "no story on any branch": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "",
    "repo": "invoices"
   },
   "no_story": [
    "feature/ABC-98"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
   "sig": "ffa6bbd1052e0cd90ff994dadf2fdfd43182cef10f28e8dd29e96d01dd3a726b",
   "stories": [
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests"
     ],
     "shown": false,
     "status": "In Progress",
     "subtasks": 3,
     "this": false,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "why": "ABC-98 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-98 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "probe": {
   "away": false,
   "branch": "main",
   "key": null,
   "service": "acme-invoices"
  }
 },
 "outside git": {
  "board": {
   "ok": false,
   "sig": "d229745168a5973aeb9b1a9fe5ab433896c5a85e55388bbedb20c7f711f68611",
   "why": "/work/loose-folder is not a git repository. Open the board in a service repo."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "/work/loose-folder is not a git repository. Open the board in a service repo."
  },
  "probe": {
   "away": false,
   "key": null,
   "service": null
  }
 },
 "sessions of closed terminals": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "closed_terminals": 1,
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 1000,
     "name": "acme-live",
     "pid": 401,
     "repo": "acme-invoices",
     "sessionId": "s-401",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "7f40a73c9831f506694d091175107cc94e70e4d7740df34447e9e35a806a1dde",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "acme-live"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 },
 "ten more sessions": {
  "board": {
   "acceptance": {
    "groups": [
     {
      "acs": "AC 2–6",
      "mark": "◐",
      "need": "",
      "state": "drafted",
      "tone": "blue",
      "what": "tests drafted in ABC-103"
     },
     {
      "acs": "AC 1",
      "mark": "○",
      "need": "needs 0.1.60",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceIssued schema declares optional integer"
     }
    ],
    "met": 0,
    "total": 6
   },
   "approved": [
    {
     "key": "ABC-101",
     "number": 353,
     "status": "approved",
     "url": "https://github.example/acme/acme-platform/pull/353"
    }
   ],
   "attention": [],
   "bar": {
    "done": 11,
    "now": 1,
    "segments": [
     {
      "steps": 5,
      "tone": "green"
     },
     {
      "steps": 4,
      "tone": "blue"
     },
     {
      "steps": 2,
      "tone": "amber"
     }
    ],
    "total": 18
   },
   "branch": "feature/ABC-102",
   "buttons": {
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "checks": [
    {
     "urls": [
      "https://registry.example/schemas/invoice/issued/0.1.60",
      "https://registry.example/schemas/invoice/issued/0.1.60/revision"
     ],
     "want": "200",
     "what": "AC 1"
    }
   ],
   "jira": null,
   "legend": [
    {
     "count": 1,
     "label": "running",
     "tone": "blue"
    },
    {
     "count": 1,
     "label": "waiting",
     "tone": "amber"
    },
    {
     "count": 1,
     "label": "approved",
     "tone": "green"
    }
   ],
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "names": {
    "due": "",
    "keys": {
     "ABC-100": "INV-7-invoices",
     "ABC-101": "INV-7-invoices",
     "ABC-102": "INV-7-invoices",
     "ABC-103": "INV-7-invoices",
     "ABC-110": "INV-8-invoices",
     "ABC-130": "ABC-130-invoices",
     "ABC-140": "INV-9-invoices"
    },
    "own": "INV-7-invoices",
    "repo": "invoices"
   },
   "news": {
    "ci": null,
    "comments": [],
    "merged": [],
    "open": [
     "https://github.example/acme/acme-platform/pull/353",
     "https://github.example/acme/acme-invoices/pull/152"
    ]
   },
   "next": "Wait for CI on PR #152, then for its review (ABC-102)",
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "now": "12:52",
   "ok": true,
   "pinned": false,
   "planning": {
    "done": true,
    "steps": [
     {
      "fact": "4 XML exports, synced 2026-10-05 11:50",
      "name": "Read",
      "state": "done"
     },
     {
      "fact": "BRIEFING.md",
      "name": "Brief",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Architecture",
      "state": "done"
     },
     {
      "fact": "",
      "name": "Survey",
      "state": "done"
     },
     {
      "fact": "WORK.md build order",
      "name": "Order",
      "state": "done"
     },
     {
      "fact": "Done, In progress, Todo",
      "name": "WORK.md",
      "state": "done"
     }
    ]
   },
   "repo": "invoices",
   "service": "acme-invoices",
   "sessions": [
    {
     "branch": "feature/ABC-103",
     "cwd": "/work/acme-invoices-ABC-103",
     "for_s": 5,
     "name": "ABC-103 tests",
     "pid": 109,
     "repo": "acme-invoices",
     "sessionId": "s-tests",
     "socket": "",
     "status": "busy",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-0",
     "pid": 300,
     "repo": "acme-invoices",
     "sessionId": "s-many-0",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-1",
     "pid": 301,
     "repo": "acme-invoices",
     "sessionId": "s-many-1",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-2",
     "pid": 302,
     "repo": "acme-invoices",
     "sessionId": "s-many-2",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-3",
     "pid": 303,
     "repo": "acme-invoices",
     "sessionId": "s-many-3",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-4",
     "pid": 304,
     "repo": "acme-invoices",
     "sessionId": "s-many-4",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-5",
     "pid": 305,
     "repo": "acme-invoices",
     "sessionId": "s-many-5",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-6",
     "pid": 306,
     "repo": "acme-invoices",
     "sessionId": "s-many-6",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-7",
     "pid": 307,
     "repo": "acme-invoices",
     "sessionId": "s-many-7",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-8",
     "pid": 308,
     "repo": "acme-invoices",
     "sessionId": "s-many-8",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-102",
     "cwd": "/work/acme-invoices",
     "for_s": 100,
     "name": "acme-9",
     "pid": 309,
     "repo": "acme-invoices",
     "sessionId": "s-many-9",
     "socket": "",
     "status": "idle",
     "story": true
    },
    {
     "branch": "feature/ABC-101",
     "cwd": "/work/acme-platform",
     "for_s": 300,
     "name": "platform-chat",
     "pid": 102,
     "repo": "acme-platform",
     "sessionId": "s-platform",
     "socket": "/run/s/102.sock",
     "status": "idle",
     "story": true
    },
    {
     "branch": "main",
     "cwd": "/work/tools",
     "for_s": 10,
     "name": "tools",
     "pid": 103,
     "repo": "tools",
     "sessionId": "s-tools",
     "socket": "/run/s/103.sock",
     "status": "busy",
     "story": false
    }
   ],
   "sig": "d27cec345b79f653373af242a3441715f487984774422555edfc86a9a48db90f",
   "slack": [],
   "stack": [
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-101",
       "id": "ABC-101",
       "key": "ABC-101",
       "mine": true,
       "number": 353,
       "title": "Schema dry-run and optional revision in InvoiceIssued",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "acme-platform"
    },
    {
     "base": "main",
     "nodes": [
      {
       "branch": "feature/ABC-98",
       "id": "",
       "key": "ABC-98",
       "mine": false,
       "number": 149,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/149"
      },
      {
       "branch": "feature/ABC-99",
       "id": "",
       "key": "ABC-99",
       "mine": false,
       "number": 150,
       "title": "",
       "url": "https://github.example/acme/acme-invoices/pull/150"
      },
      {
       "branch": "feature/ABC-102",
       "id": "ABC-102",
       "key": "ABC-102",
       "mine": true,
       "number": 152,
       "title": "Publish revision from invoices.revision",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "acme-invoices"
    }
   ],
   "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353",
   "stories": [
    {
     "branches": [
      "feature/ABC-102"
     ],
     "closed": false,
     "key": "ABC-100",
     "kind": "story",
     "sessions": [
      "ABC-103 tests",
      "acme-0",
      "acme-1",
      "acme-2",
      "acme-3",
      "acme-4",
      "acme-5",
      "acme-6",
      "acme-7",
      "acme-8",
      "acme-9"
     ],
     "shown": true,
     "status": "In Progress",
     "subtasks": 3,
     "this": true,
     "title": "INV-7: InvoiceIssued Reports the Revision It Reflects"
    },
    {
     "branches": [
      "feature/ABC-111"
     ],
     "closed": false,
     "key": "ABC-110",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "Blocked",
     "subtasks": 2,
     "this": false,
     "title": "INV-8: Credit Notes Name the Invoice They Correct"
    },
    {
     "branches": [],
     "closed": false,
     "key": "ABC-140",
     "kind": "story",
     "sessions": [],
     "shown": false,
     "status": "To Do",
     "subtasks": 0,
     "this": false,
     "title": "INV-9: Refund Notes Carry Their Reason"
    },
    {
     "branches": [],
     "closed": true,
     "key": "ABC-130",
     "kind": "bug",
     "sessions": [],
     "shown": false,
     "status": "Closed",
     "subtasks": 0,
     "this": false,
     "title": "Totals round the wrong way"
    }
   ],
   "story": {
    "code": "INV-7",
    "folder": "/fixture/tickets/acme-invoices/ABC-100",
    "key": "ABC-100",
    "kind": "story",
    "title": "InvoiceIssued Reports the Revision It Reflects",
    "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
   },
   "subtasks": [
    {
     "acs": [],
     "active": true,
     "base": "",
     "blocker": "",
     "branch": "feature/ABC-101",
     "brief": "approved",
     "current": false,
     "done": 5,
     "drafted": false,
     "group": "approved",
     "has_branch": true,
     "id": "ABC-101",
     "key": "ABC-101",
     "next": "Merge PR #353",
     "now": 0,
     "part": "",
     "pr": {
      "number": 353,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-platform/pull/353"
     },
     "prs": [
      {
       "approvals": 1,
       "base": "main",
       "branch": "feature/ABC-101",
       "changes": 0,
       "ci": "CI: 2 passed",
       "ci_failed": [],
       "ci_optional": 0,
       "ci_state": "passed",
       "comments": 0,
       "follow": false,
       "number": 353,
       "state": "OPEN",
       "status": "approved",
       "threads": 0,
       "title": "Add optional revision to InvoiceIssued",
       "todo": "Merge PR #353",
       "tone": "green",
       "url": "https://github.example/acme/acme-platform/pull/353"
      }
     ],
     "repo": "/work/acme-platform",
     "state": "approved · PR #353",
     "steps": [
      {
       "fact": "feature/ABC-101 from main",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "in acme-platform",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #353 into main · CI passed",
       "name": "Hand over",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Schema dry-run and optional revision in InvoiceIssued",
     "tone": "green",
     "version": "",
     "waits": "",
     "where": "platform"
    },
    {
     "acs": [],
     "active": true,
     "base": "feature/ABC-99",
     "blocker": "",
     "branch": "feature/ABC-102",
     "brief": "CI running",
     "current": true,
     "done": 4,
     "drafted": false,
     "group": "running",
     "has_branch": true,
     "id": "ABC-102",
     "key": "ABC-102",
     "next": "Wait for CI on PR #152, then for its review",
     "now": 1,
     "part": "",
     "pr": {
      "number": 152,
      "state": "OPEN",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     },
     "prs": [
      {
       "approvals": 0,
       "base": "feature/ABC-99",
       "branch": "feature/ABC-102",
       "changes": 0,
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Publish revision from invoices.revision",
       "todo": "Wait for CI on PR #152, then for its review",
       "tone": "blue",
       "url": "https://github.example/acme/acme-invoices/pull/152"
      }
     ],
     "repo": "/work/acme-invoices",
     "state": "CI running · PR #152",
     "steps": [
      {
       "fact": "feature/ABC-102 from feature/ABC-99",
       "name": "Branch",
       "state": "done"
      },
      {
       "fact": "4 of 5 todo items done",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full reactor run green: 1014 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "full build passed",
       "name": "Verify",
       "state": "done"
      },
      {
       "fact": "PR #152 into feature/ABC-99 · CI running",
       "name": "Hand over",
       "state": "now"
      },
      {
       "fact": "after #150 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Publish revision from invoices.revision",
     "tone": "blue",
     "version": "",
     "waits": "",
     "where": ""
    },
    {
     "acs": [
      {
       "box": false,
       "n": 2,
       "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: correction at 1 → republished with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `ce_sequence` = invoice version, never the revision"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
      }
     ],
     "active": false,
     "base": "feature/ABC-102",
     "blocker": "",
     "branch": "feature/ABC-103",
     "brief": "waits for #353",
     "current": false,
     "done": 2,
     "drafted": true,
     "group": "waiting",
     "has_branch": false,
     "id": "ABC-103",
     "key": "ABC-103",
     "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
     "now": 0,
     "part": "",
     "pr": null,
     "prs": [],
     "repo": "/work/acme-invoices",
     "state": "drafted · waits for #353",
     "steps": [
      {
       "fact": "no branch yet, draft in draft-ABC-103/",
       "name": "Branch",
       "state": "todo"
      },
      {
       "fact": "drafted in draft-ABC-103/",
       "name": "Code",
       "state": "done"
      },
      {
       "fact": "full build green (worktree, 102 + 103): 1023 tests",
       "name": "Tests",
       "state": "done"
      },
      {
       "fact": "",
       "name": "Verify",
       "state": "todo"
      },
      {
       "fact": "",
       "name": "Hand over",
       "state": "todo"
      },
      {
       "fact": "after feature/ABC-102 merges",
       "name": "Merged",
       "state": "todo"
      }
     ],
     "title": "Tests: revision reporting and non-ordering",
     "tone": "amber",
     "version": "0.1.60",
     "waits": "#353 to merge, then the 0.1.60 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release"
  },
  "jira": {
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Publish revision): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
    }
   ],
   "events": [
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-102",
     "what": "status: In Progress → In Review",
     "who": "rev.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-102",
     "kind": "comment",
     "url": "https://jira.example/browse/ABC-102?focusedCommentId=1",
     "what": "comment: QA passed on dev",
     "who": "qa.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-200",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-200",
     "what": "assigned to qa.one",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "status: Closed → Open",
     "who": "pm.one"
    },
    {
     "at": "Oct 6",
     "key": "ABC-103",
     "kind": "change",
     "url": "https://jira.example/browse/ABC-103",
     "what": "assigned to you",
     "who": "pm.one"
    }
   ],
   "new": 5,
   "ok": true,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "updated": "2026-10-06T08:00:00+0000",
     "url": "https://jira.example/browse/ABC-100",
     "via": ""
    },
    {
     "assignee": "dev.one",
     "closed": true,
     "how": "",
     "key": "ABC-101",
     "rel": "subtask",
     "status": "Done",
     "summary": "Schema dry-run",
     "updated": "2026-10-05T12:00:00+0000",
     "url": "https://jira.example/browse/ABC-101",
     "via": "ABC-100"
    },
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-102",
     "rel": "subtask",
     "status": "In Review",
     "summary": "Publish revision",
     "updated": "2026-10-06T09:05:00+0000",
     "url": "https://jira.example/browse/ABC-102",
     "via": "ABC-100"
    },
    {
     "assignee": "you",
     "closed": false,
     "how": "",
     "key": "ABC-103",
     "rel": "subtask",
     "status": "Open",
     "summary": "Tests",
     "updated": "2026-10-06T10:20:00+0000",
     "url": "https://jira.example/browse/ABC-103",
     "via": "ABC-100"
    },
    {
     "assignee": "qa.one",
     "closed": false,
     "how": "relates to",
     "key": "ABC-200",
     "prs": [
      {
       "base": "main",
       "number": 44,
       "repo": "acme-ledger",
       "run": "",
       "state": "open",
       "title": "Show the revision on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the revision from InvoiceIssued",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Consumer of the revision",
     "updated": "2026-10-06T09:30:00+0000",
     "url": "https://jira.example/browse/ABC-200",
     "via": "ABC-100"
    }
   ],
   "why": ""
  },
  "probe": {
   "away": false,
   "branch": "feature/ABC-102",
   "key": "ABC-102",
   "service": "acme-invoices"
  }
 }
}
