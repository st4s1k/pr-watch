// Written by the program's test (UPDATE_FIXTURE=1 cargo test answer): its board on the fixture.
export default {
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
  "summary": "5 drafted · 1 waiting",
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
 "counts": {
  "busy": 2,
  "open_prs": 4,
  "percent": 61,
  "planned": 6,
  "subtasks": 3
 },
 "jira": {
  "blocked": 0,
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
  "open": 3,
  "tickets": [
   {
    "assignee": "dev.one",
    "closed": false,
    "how": "",
    "key": "ABC-100",
    "rel": "story",
    "status": "In Progress",
    "summary": "InvoiceIssued Reports the Revision It Reflects",
    "tone": "blue",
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
    "tone": "dim",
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
    "tone": "blue",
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
    "tone": null,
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
    "tone": "blue",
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
 "sig": "9b2c2d354e661ce57d53dc72494357cc49c76f214c3e9d2b6b7323006a7ec095",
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
}
