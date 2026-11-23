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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98",
    "feature/ABC-111"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "head": "9bc0d3ebbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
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
   "no_story": [],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": true,
    "tickets": [],
    "why": ""
   },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
 "a new ticket": {
  "board": {
   "me": {
    "name": "ABC-100",
    "sessionId": "s-own"
   },
   "no_story": [],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
   "jira": {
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": true,
    "tickets": [],
    "why": ""
   },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "test",
         "note": "",
         "required": true,
         "url": "https://github.example/acme/acme-invoices/actions/runs/7/job/9"
        }
       ],
       "ci": "CI 402668: 2 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "head": "1edced6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "test",
         "note": "",
         "required": true,
         "url": "https://github.example/acme/acme-invoices/actions/runs/7/job/9"
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running, 1 failed (test) · 1 optional check failed",
       "ci_failed": [
        "test"
       ],
       "ci_optional": 1,
       "ci_state": "failed",
       "comments": 0,
       "follow": false,
       "head": "1edced6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "test",
         "note": "",
         "required": true,
         "url": "https://github.example/acme/acme-invoices/actions/runs/7/job/9"
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running, 1 failed (test) · 1 optional check failed",
       "ci_failed": [
        "test"
       ],
       "ci_optional": 1,
       "ci_state": "failed",
       "comments": 0,
       "follow": false,
       "head": "1edced6aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "T1",
         "key": "C1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/Invoice.kt:42"
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "T1",
         "key": "C1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/Invoice.kt:42"
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": true,
    "tickets": [],
    "why": ""
   },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "T1",
         "key": "C1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/Invoice.kt:42"
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "no_story": [],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "T1",
         "key": "C1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/Invoice.kt:42"
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "T1",
         "key": "C1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/Invoice.kt:42"
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": true,
    "tickets": [],
    "why": ""
   },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-500",
   "tickets": [],
   "why": ""
  },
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": true,
    "tickets": [],
    "why": ""
   },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": true,
    "tickets": [],
    "why": ""
   },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-140",
   "tickets": [],
   "why": ""
  },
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
   "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
  },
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 1,
       "follow": false,
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "T1",
         "key": "C1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/Invoice.kt:42"
        }
       ],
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
   "why": "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
  },
  "jira": {
   "events": [],
   "new": 0,
   "ok": false,
   "tickets": [],
   "why": "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
  },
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
   "jira": {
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
       "checks": [
        {
         "bucket": "fail",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
       "ci": "CI 402668: 1 running, 1 failed (build)",
       "ci_failed": [
        "build"
       ],
       "ci_optional": 0,
       "ci_state": "failed",
       "comments": 1,
       "follow": false,
       "head": "637f1c83",
       "number": 152,
       "said": [
        {
         "by": "rev.one",
         "id": "C1",
         "key": "T1",
         "kind": "thread",
         "text": "Why null?",
         "url": "https://github.example/c1",
         "where": "src/A.kt:3"
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-110",
   "tickets": [],
   "why": ""
  },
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
   "events": [],
   "new": 0,
   "ok": true,
   "story": "ABC-140",
   "tickets": [],
   "why": ""
  },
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
   "no_story": [
    "feature/ABC-99",
    "feature/ABC-98"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
    "events": [],
    "new": 0,
    "ok": false,
    "tickets": [],
    "why": "No Jira credentials."
   },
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "no_story": [
    "feature/ABC-98"
   ],
   "ok": false,
   "repo": "invoices",
   "service": "acme-invoices",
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
   "jira": {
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
       "checks": [
        {
         "bucket": "pass",
         "name": "build",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "validate-schemas",
         "note": "",
         "required": true,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "Code Quality",
         "note": "",
         "required": false,
         "url": ""
        }
       ],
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
       "checks": [
        {
         "bucket": "pass",
         "name": "labeler",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "fail",
         "name": "scan",
         "note": "",
         "required": false,
         "url": ""
        },
        {
         "bucket": "pass",
         "name": "stale-main",
         "note": "",
         "required": true,
         "url": ""
        }
       ],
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
