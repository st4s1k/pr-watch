// Written by tools/fixture.mjs: the reader's board on the fixture.
export default {
 "ok": true,
 "now": "12:52",
 "service": "acme-invoices",
 "branch": "feature/ABC-102",
 "pinned": false,
 "repo": "invoices",
 "story": {
  "key": "ABC-100",
  "code": "INV-7",
  "title": "InvoiceIssued Reports the Revision It Reflects",
  "kind": "story",
  "folder": "/fixture/tickets/acme-invoices/ABC-100",
  "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
 },
 "planning": {
  "done": true,
  "steps": [
   {
    "name": "Read",
    "state": "done",
    "fact": "4 XML exports, synced 2026-10-05 11:50"
   },
   {
    "name": "Brief",
    "state": "done",
    "fact": "BRIEFING.md"
   },
   {
    "name": "Architecture",
    "state": "done",
    "fact": ""
   },
   {
    "name": "Survey",
    "state": "done",
    "fact": ""
   },
   {
    "name": "Order",
    "state": "done",
    "fact": "WORK.md build order"
   },
   {
    "name": "WORK.md",
    "state": "done",
    "fact": "Done, In progress, Todo"
   }
  ]
 },
 "subtasks": [
  {
   "id": "ABC-101",
   "part": "",
   "key": "ABC-101",
   "title": "Schema dry-run and optional revision in InvoiceIssued",
   "where": "platform",
   "repo": "/work/acme-platform",
   "current": false,
   "active": true,
   "group": "approved",
   "tone": "green",
   "state": "approved · PR #353",
   "brief": "approved",
   "steps": [
    {
     "name": "Branch",
     "state": "done",
     "fact": "feature/ABC-101 from main"
    },
    {
     "name": "Code",
     "state": "done",
     "fact": "in acme-platform"
    },
    {
     "name": "Tests",
     "state": "done",
     "fact": ""
    },
    {
     "name": "Verify",
     "state": "done",
     "fact": ""
    },
    {
     "name": "Hand over",
     "state": "done",
     "fact": "PR #353 into main · CI passed"
    },
    {
     "name": "Merged",
     "state": "todo",
     "fact": ""
    }
   ],
   "done": 5,
   "now": 0,
   "pr": {
    "number": 353,
    "url": "https://github.example/acme/acme-platform/pull/353",
    "state": "OPEN"
   },
   "prs": [
    {
     "number": 353,
     "url": "https://github.example/acme/acme-platform/pull/353",
     "state": "OPEN",
     "title": "Add optional revision to InvoiceIssued",
     "follow": false,
     "ci": "CI: 2 passed",
     "ci_state": "passed",
     "ci_failed": [],
     "ci_optional": 0,
     "branch": "feature/ABC-101",
     "base": "main",
     "status": "approved",
     "tone": "green",
     "todo": "Merge PR #353",
     "approvals": 1,
     "changes": 0,
     "comments": 0,
     "threads": 0,
     "checks": [
      {
       "name": "build",
       "bucket": "pass",
       "required": true,
       "url": "",
       "note": ""
      },
      {
       "name": "validate-schemas",
       "bucket": "pass",
       "required": true,
       "url": "",
       "note": ""
      },
      {
       "name": "Code Quality",
       "bucket": "pass",
       "required": false,
       "url": "",
       "note": ""
      }
     ]
    }
   ],
   "branch": "feature/ABC-101",
   "has_branch": true,
   "base": "",
   "drafted": false,
   "waits": "",
   "next": "Merge PR #353",
   "blocker": "",
   "acs": [],
   "version": ""
  },
  {
   "id": "ABC-102",
   "part": "",
   "key": "ABC-102",
   "title": "Publish revision from invoices.revision",
   "where": "",
   "repo": "/work/acme-invoices",
   "current": true,
   "active": true,
   "group": "running",
   "tone": "blue",
   "state": "CI running · PR #152",
   "brief": "CI running",
   "steps": [
    {
     "name": "Branch",
     "state": "done",
     "fact": "feature/ABC-102 from feature/ABC-99"
    },
    {
     "name": "Code",
     "state": "done",
     "fact": "4 of 5 todo items done"
    },
    {
     "name": "Tests",
     "state": "done",
     "fact": "full reactor run green: 1014 tests"
    },
    {
     "name": "Verify",
     "state": "done",
     "fact": "full build passed"
    },
    {
     "name": "Hand over",
     "state": "now",
     "fact": "PR #152 into feature/ABC-99 · CI running"
    },
    {
     "name": "Merged",
     "state": "todo",
     "fact": "after #150 merges"
    }
   ],
   "done": 4,
   "now": 1,
   "pr": {
    "number": 152,
    "url": "https://github.example/acme/acme-invoices/pull/152",
    "state": "OPEN"
   },
   "prs": [
    {
     "number": 152,
     "url": "https://github.example/acme/acme-invoices/pull/152",
     "state": "OPEN",
     "title": "Publish revision from invoices.revision",
     "follow": false,
     "ci": "CI 402668: 1 passed, 1 running · 1 optional check failed",
     "ci_state": "running",
     "ci_failed": [],
     "ci_optional": 1,
     "branch": "feature/ABC-102",
     "base": "feature/ABC-99",
     "status": "CI running",
     "tone": "blue",
     "todo": "Wait for CI on PR #152, then for its review",
     "approvals": 0,
     "changes": 0,
     "comments": 0,
     "threads": 0,
     "checks": [
      {
       "name": "labeler",
       "bucket": "pass",
       "required": false,
       "url": "",
       "note": ""
      },
      {
       "name": "scan",
       "bucket": "fail",
       "required": false,
       "url": "",
       "note": ""
      },
      {
       "name": "stale-main",
       "bucket": "pass",
       "required": true,
       "url": "",
       "note": ""
      }
     ]
    }
   ],
   "branch": "feature/ABC-102",
   "has_branch": true,
   "base": "feature/ABC-99",
   "drafted": false,
   "waits": "",
   "next": "Wait for CI on PR #152, then for its review",
   "blocker": "",
   "acs": [],
   "version": ""
  },
  {
   "id": "ABC-103",
   "part": "",
   "key": "ABC-103",
   "title": "Tests: revision reporting and non-ordering",
   "where": "",
   "repo": "/work/acme-invoices",
   "current": false,
   "active": false,
   "group": "waiting",
   "tone": "amber",
   "state": "drafted · waits for #353",
   "brief": "waits for #353",
   "steps": [
    {
     "name": "Branch",
     "state": "todo",
     "fact": "no branch yet, draft in draft-ABC-103/"
    },
    {
     "name": "Code",
     "state": "done",
     "fact": "drafted in draft-ABC-103/"
    },
    {
     "name": "Tests",
     "state": "done",
     "fact": "full build green (worktree, 102 + 103): 1023 tests"
    },
    {
     "name": "Verify",
     "state": "todo",
     "fact": ""
    },
    {
     "name": "Hand over",
     "state": "todo",
     "fact": ""
    },
    {
     "name": "Merged",
     "state": "todo",
     "fact": "after feature/ABC-102 merges"
    }
   ],
   "done": 2,
   "now": 0,
   "pr": null,
   "prs": [],
   "branch": "feature/ABC-103",
   "has_branch": false,
   "base": "feature/ABC-102",
   "drafted": true,
   "waits": "#353 to merge, then the 0.1.60 release",
   "next": "bump schemas.version 0.1.58 → 0.1.60 once released",
   "blocker": "",
   "acs": [
    {
     "n": 2,
     "box": false,
     "text": "AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0"
    },
    {
     "n": 3,
     "box": false,
     "text": "AC 3: correction at 1 → republished with 1"
    },
    {
     "n": 4,
     "box": false,
     "text": "AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never disagree with the row)"
    },
    {
     "n": 5,
     "box": false,
     "text": "AC 5: `ce_sequence` = invoice version, never the revision"
    },
    {
     "n": 1,
     "box": false,
     "text": "AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates"
    },
    {
     "n": 6,
     "box": false,
     "text": "AC 6: `InvoiceVoided` schema declares no `revision`"
    }
   ],
   "version": "0.1.60"
  }
 ],
 "bar": {
  "done": 11,
  "now": 1,
  "total": 18,
  "segments": [
   {
    "tone": "green",
    "steps": 5
   },
   {
    "tone": "blue",
    "steps": 4
   },
   {
    "tone": "amber",
    "steps": 2
   }
  ]
 },
 "legend": [
  {
   "label": "running",
   "count": 1,
   "tone": "blue"
  },
  {
   "label": "waiting",
   "count": 1,
   "tone": "amber"
  },
  {
   "label": "approved",
   "count": 1,
   "tone": "green"
  }
 ],
 "acceptance": {
  "total": 6,
  "met": 0,
  "groups": [
   {
    "state": "drafted",
    "mark": "◐",
    "tone": "blue",
    "acs": "AC 2–6",
    "what": "tests drafted in ABC-103",
    "need": ""
   },
   {
    "state": "waits",
    "mark": "○",
    "tone": "amber",
    "acs": "AC 1",
    "what": "InvoiceIssued schema declares optional integer",
    "need": "needs 0.1.60"
   }
  ]
 },
 "stack": [
  {
   "repo": "acme-platform",
   "base": "main",
   "nodes": [
    {
     "branch": "feature/ABC-101",
     "number": 353,
     "url": "https://github.example/acme/acme-platform/pull/353",
     "key": "ABC-101",
     "id": "ABC-101",
     "mine": true,
     "title": "Schema dry-run and optional revision in InvoiceIssued"
    }
   ]
  },
  {
   "repo": "acme-invoices",
   "base": "main",
   "nodes": [
    {
     "branch": "feature/ABC-98",
     "number": 149,
     "url": "https://github.example/acme/acme-invoices/pull/149",
     "key": "ABC-98",
     "id": "",
     "mine": false,
     "title": ""
    },
    {
     "branch": "feature/ABC-99",
     "number": 150,
     "url": "https://github.example/acme/acme-invoices/pull/150",
     "key": "ABC-99",
     "id": "",
     "mine": false,
     "title": ""
    },
    {
     "branch": "feature/ABC-102",
     "number": 152,
     "url": "https://github.example/acme/acme-invoices/pull/152",
     "key": "ABC-102",
     "id": "ABC-102",
     "mine": true,
     "title": "Publish revision from invoices.revision"
    }
   ]
  }
 ],
 "next": "Wait for CI on PR #152, then for its review (ABC-102)",
 "waits": "ABC-103 waits for #353 to merge, then the 0.1.60 release",
 "attention": [],
 "approved": [
  {
   "number": 353,
   "url": "https://github.example/acme/acme-platform/pull/353",
   "status": "approved",
   "key": "ABC-101"
  }
 ],
 "sessions": [
  {
   "name": "ABC-103 tests",
   "sessionId": "s-tests",
   "pid": 109,
   "cwd": "/work/acme-invoices-ABC-103",
   "repo": "acme-invoices",
   "branch": "feature/ABC-103",
   "status": "busy",
   "for_s": 5,
   "socket": "",
   "story": true
  },
  {
   "name": "platform-chat",
   "sessionId": "s-platform",
   "pid": 102,
   "cwd": "/work/acme-platform",
   "repo": "acme-platform",
   "branch": "feature/ABC-101",
   "status": "idle",
   "for_s": 300,
   "socket": "/tmp/s/102.sock",
   "story": true
  },
  {
   "name": "tools",
   "sessionId": "s-tools",
   "pid": 103,
   "cwd": "/work/tools",
   "repo": "tools",
   "branch": "main",
   "status": "busy",
   "for_s": 10,
   "socket": "/tmp/s/103.sock",
   "story": false
  }
 ],
 "me": {
  "name": "ABC-100",
  "sessionId": "s-own"
 },
 "stories": [
  {
   "key": "ABC-100",
   "title": "INV-7: InvoiceIssued Reports the Revision It Reflects",
   "status": "In Progress",
   "kind": "story",
   "subtasks": 3,
   "branches": [
    "feature/ABC-102"
   ],
   "sessions": [
    "ABC-103 tests"
   ],
   "this": true,
   "shown": true,
   "closed": false
  },
  {
   "key": "ABC-110",
   "title": "INV-8: Credit Notes Name the Invoice They Correct",
   "status": "Blocked",
   "kind": "story",
   "subtasks": 2,
   "branches": [
    "feature/ABC-111"
   ],
   "sessions": [],
   "this": false,
   "shown": false,
   "closed": false
  },
  {
   "key": "ABC-140",
   "title": "INV-9: Refund Notes Carry Their Reason",
   "status": "To Do",
   "kind": "story",
   "subtasks": 0,
   "branches": [],
   "sessions": [],
   "this": false,
   "shown": false,
   "closed": false
  },
  {
   "key": "ABC-130",
   "title": "Totals round the wrong way",
   "status": "Closed",
   "kind": "bug",
   "subtasks": 0,
   "branches": [],
   "sessions": [],
   "this": false,
   "shown": false,
   "closed": true
  }
 ],
 "no_story": [
  "feature/ABC-99",
  "feature/ABC-98"
 ],
 "jira": {
  "ok": true,
  "why": "",
  "new": 5,
  "events": [
   {
    "key": "ABC-102",
    "at": "Oct 6",
    "who": "rev.one",
    "kind": "change",
    "what": "status: In Progress → In Review",
    "url": "https://jira.example/browse/ABC-102"
   },
   {
    "key": "ABC-102",
    "at": "Oct 6",
    "who": "qa.one",
    "kind": "comment",
    "what": "comment: QA passed on dev",
    "url": "https://jira.example/browse/ABC-102?focusedCommentId=1"
   },
   {
    "key": "ABC-200",
    "at": "Oct 6",
    "who": "pm.one",
    "kind": "change",
    "what": "assigned to qa.one",
    "url": "https://jira.example/browse/ABC-200"
   },
   {
    "key": "ABC-103",
    "at": "Oct 6",
    "who": "pm.one",
    "kind": "change",
    "what": "status: Closed → Open",
    "url": "https://jira.example/browse/ABC-103"
   },
   {
    "key": "ABC-103",
    "at": "Oct 6",
    "who": "pm.one",
    "kind": "change",
    "what": "assigned to you",
    "url": "https://jira.example/browse/ABC-103"
   }
  ],
  "tickets": [
   {
    "key": "ABC-100",
    "rel": "story",
    "summary": "InvoiceIssued Reports the Revision It Reflects",
    "status": "In Progress",
    "via": "",
    "how": "",
    "assignee": "dev.one",
    "updated": "2026-10-06T08:00:00+0000",
    "closed": false,
    "url": "https://jira.example/browse/ABC-100"
   },
   {
    "key": "ABC-101",
    "rel": "subtask",
    "summary": "Schema dry-run",
    "status": "Done",
    "via": "ABC-100",
    "how": "",
    "assignee": "dev.one",
    "updated": "2026-10-05T12:00:00+0000",
    "closed": true,
    "url": "https://jira.example/browse/ABC-101"
   },
   {
    "key": "ABC-102",
    "rel": "subtask",
    "summary": "Publish revision",
    "status": "In Review",
    "via": "ABC-100",
    "how": "",
    "assignee": "dev.one",
    "updated": "2026-10-06T09:05:00+0000",
    "closed": false,
    "url": "https://jira.example/browse/ABC-102"
   },
   {
    "key": "ABC-103",
    "rel": "subtask",
    "summary": "Tests",
    "status": "Open",
    "via": "ABC-100",
    "how": "",
    "assignee": "you",
    "updated": "2026-10-06T10:20:00+0000",
    "closed": false,
    "url": "https://jira.example/browse/ABC-103"
   },
   {
    "key": "ABC-200",
    "rel": "linked",
    "summary": "Consumer of the revision",
    "status": "In QA",
    "via": "ABC-100",
    "how": "relates to",
    "assignee": "qa.one",
    "updated": "2026-10-06T09:30:00+0000",
    "closed": false,
    "url": "https://jira.example/browse/ABC-200",
    "prs": [
     {
      "number": 44,
      "url": "https://github.example/acme/acme-ledger/pull/44",
      "repo": "acme-ledger",
      "title": "Show the revision on the ledger page",
      "base": "main",
      "state": "open",
      "run": ""
     },
     {
      "number": 41,
      "url": "https://github.example/acme/acme-ledger/pull/41",
      "repo": "acme-ledger",
      "title": "[ABC-200] Read the revision from InvoiceIssued",
      "base": "main",
      "state": "deployed",
      "run": "https://github.example/acme/acme-ledger/actions/runs/901"
     }
    ]
   }
  ]
 },
 "slack": [],
 "checks": [
  {
   "what": "AC 1",
   "want": "200",
   "urls": [
    "https://registry.example/schemas/invoice/issued/0.1.60",
    "https://registry.example/schemas/invoice/issued/0.1.60/revision"
   ]
  }
 ],
 "buttons": {
  "work": "/fixture/tickets/acme-invoices/ABC-100/WORK.md"
 },
 "status": "ABC-100 · 11/18 · 101 approved · 102 CI running · 103 waits for #353"
}
