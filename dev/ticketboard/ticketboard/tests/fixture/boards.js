// Written by the program's test (UPDATE_FIXTURE=1 cargo test answer): its answers in the made-up worlds of scenarios.json, one whole and of each only what differs from it (worlds.ts puts them together).
export default {
 "base": {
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
      "need": "needs 0.4.20",
      "state": "waits",
      "tone": "amber",
      "what": "InvoiceMailed letter carries an optional footer"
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
      "https://printing.example/letters/invoice/mailed/0.4.20",
      "https://printing.example/letters/invoice/mailed/0.4.20/language"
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
   "sig": "f906fd26ee64b9e02bc1db072192a7f688e997397b3164d411b9573783ac735e",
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
       "title": "Letter preview and optional language in InvoiceMailed",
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
       "title": "Display language from invoices.language",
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
     "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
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
     "title": "INV-8: Gift Notes Name the Invoice They Correct"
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
     "title": "INV-9: Refund Notes Carry Their Stamps"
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
    "title": "InvoiceMailed Shows the Language It Is Sent In",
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
       "title": "Add optional language to InvoiceMailed",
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
     "title": "Letter preview and optional language in InvoiceMailed",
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
       "ci": "CI 507112: 1 passed, 1 running · 1 optional check failed",
       "ci_failed": [],
       "ci_optional": 1,
       "ci_state": "running",
       "comments": 0,
       "follow": false,
       "number": 152,
       "state": "OPEN",
       "status": "CI running",
       "threads": 0,
       "title": "Display language from invoices.language",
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
       "fact": "full reactor run green: 2051 tests",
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
     "title": "Display language from invoices.language",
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
       "text": "AC 2: first email → `InvoiceMailed.language` 0, `invoices.language` 0"
      },
      {
       "box": false,
       "n": 3,
       "text": "AC 3: reminder at 1 → mailed again with 1"
      },
      {
       "box": false,
       "n": 4,
       "text": "AC 4: a bounced letter → nothing mailed (a bounce prints nothing, so the page can never differ from the label)"
      },
      {
       "box": false,
       "n": 5,
       "text": "AC 5: `page_count` = invoice pages, never the language"
      },
      {
       "box": false,
       "n": 1,
       "text": "AC 1 (needs release): `InvoiceMailed` letter carries an optional footer; a letter without it prints"
      },
      {
       "box": false,
       "n": 6,
       "text": "AC 6: `InvoiceBinned` letter carries no `language`"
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
     "next": "bump letters.version 0.4.18 → 0.4.20 once released",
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
       "fact": "full build green (worktree, 102 + 103): 2060 tests",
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
     "title": "Tests: language fallback and odd alphabets",
     "tone": "amber",
     "version": "0.4.20",
     "waits": "#353 to merge, then the 0.4.20 release",
     "where": ""
    }
   ],
   "waits": "ABC-103 waits for #353 to merge, then the 0.4.20 release"
  },
  "jira": {
   "blocked": 0,
   "comments": [
    {
     "key": "jira:ABC-102:1",
     "line": "ABC-102 (Display language): Jira comment by qa.one: \"QA passed on dev\" (comment 1, https://jira.example/browse/ABC-102?focusedCommentId=1)"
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
   "open": 3,
   "story": "ABC-100",
   "tickets": [
    {
     "assignee": "dev.one",
     "closed": false,
     "how": "",
     "key": "ABC-100",
     "rel": "story",
     "status": "In Progress",
     "summary": "InvoiceMailed Shows the Language It Is Sent In",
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
     "summary": "Letter preview",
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
     "summary": "Display language",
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
       "title": "Show the language on the ledger page",
       "url": "https://github.example/acme/acme-ledger/pull/44"
      },
      {
       "base": "main",
       "number": 41,
       "repo": "acme-ledger",
       "run": "https://github.example/acme/acme-ledger/actions/runs/901",
       "state": "deployed",
       "title": "[ABC-200] Read the language from InvoiceMailed",
       "url": "https://github.example/acme/acme-ledger/pull/41"
      }
     ],
     "rel": "linked",
     "status": "In QA",
     "summary": "Template of the language",
     "tone": "blue",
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
 "worlds": {
  "ABC-110's exports gone": {
   "board": {
    "names": {
     "keys": {
      "ABC-110": "<gone>"
     }
    },
    "no_story": [
     "feature/ABC-99",
     "feature/ABC-98",
     "feature/ABC-111"
    ],
    "sig": "fc4c8dc5fc79277da592e61f6f80a0c089be7d055c9e59c44aa7f33807f42a14",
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
      "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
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
      "title": "INV-9: Refund Notes Carry Their Stamps"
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
    ]
   }
  },
  "ABC-110's exports gone, ABC-110": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-110": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "no_story": [
     "feature/ABC-99",
     "feature/ABC-98",
     "feature/ABC-111"
    ],
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "220c1e72e7f862518c639dbf9bd75712917efa84656d4cc10ba25feb42d15760",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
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
      "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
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
      "title": "INV-9: Refund Notes Carry Their Stamps"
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
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "ABC-110 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "ABC-110 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "moves": []
  },
  "GitHub does not answer for a key": {
   "jira": {
    "tickets": {
     "<items>": {
      "4": {
       "prs": "<gone>"
      }
     }
    }
   }
  },
  "GitHub does not answer for a key, ABC-100": {
   "board": {
    "pinned": true,
    "sig": "4ea2742967d57293f54f1097cad14800e9aad13b1ecc34e6c6ee6fc06e0779b9"
   },
   "jira": {
    "tickets": {
     "<items>": {
      "4": {
       "prs": "<gone>"
      }
     }
    }
   },
   "moves": []
  },
  "a PR merged": {
   "board": {
    "approved": [],
    "bar": {
     "done": 12,
     "segments": {
      "<items>": {
       "0": {
        "steps": 6
       }
      }
     }
    },
    "counts": {
     "open_prs": 3,
     "percent": 67
    },
    "legend": {
     "<items>": {
      "2": {
       "label": "merged"
      }
     }
    },
    "news": {
     "merged": [
      {
       "key": "https://github.example/acme/acme-platform/pull/353",
       "line": "PR #353 in acme-platform (ABC-101: Add optional language to InvoiceMailed) is merged into main. ABC-103 waited for it."
      }
     ],
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "sig": "c013acea18c0eba2a3bb6a7be3f3317d626ed2d93e29f230f9e73e49b8fc3173",
    "stack": {
     "<items>": {
      "0": {
       "nodes": {
        "<items>": {
         "0": {
          "number": null,
          "url": ""
         }
        }
       }
      }
     }
    },
    "status": "ABC-100 · 12/18 · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "active": false,
       "brief": "merged",
       "done": 6,
       "group": "merged",
       "next": "",
       "pr": {
        "state": "MERGED"
       },
       "prs": {
        "<items>": {
         "0": {
          "approvals": 0,
          "ci": "",
          "ci_state": "",
          "state": "MERGED",
          "status": "merged",
          "todo": ""
         }
        }
       },
       "state": "merged · PR #353",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #353 into main"
         },
         "5": {
          "fact": "#353 merged ",
          "state": "done"
         }
        }
       }
      }
     }
    }
   }
  },
  "a PR with a new head": {
   "board": {
    "news": {
     "ci": [
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 9bc0d3e stale-main green",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): stale-main on 9bc0d3e: green",
       "quiet": true
      }
     ]
    },
    "sig": "0172b5c38171dbea6c66289eca4d843747313f2f5d8a5b22fcc642773476b546"
   }
  },
  "a branch with no ticket key": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "no_story": [],
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "b78df324ce63d055c7aafc4e716edd4576d3ebda9f2e75c4f4e8b9240d90df9c",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
   },
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "a closed story's branch": {
   "board": {
    "sig": "2705d11bd973968f04e16a844f37c0909ef57dfc8dc63aaddd9b6980d57bce8a",
    "stories": {
     "<items>": {
      "3": {
       "branches": [
        "feature/ABC-130-fix"
       ]
      }
     }
    }
   }
  },
  "a closed story's branch, ABC-110": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 12
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 2
    },
    "legend": [
     {
      "count": 2,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-111": "INV-8-invoices",
      "ABC-112": "INV-8-invoices"
     },
     "own": "INV-8-invoices"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "2 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "d57fccc17ccf93193b37d5faa839316cfd683650931839398bf5323f6a574c34",
    "stack": [],
    "status": "ABC-110 · 0/12",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      },
      "1": {
       "shown": true
      },
      "3": {
       "branches": [
        "feature/ABC-130-fix"
       ]
      }
     }
    },
    "story": {
     "code": "INV-8",
     "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
     "key": "ABC-110",
     "title": "Gift Notes Name the Invoice They Correct",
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
      "title": "Gift note signatures.",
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
    "open": 0,
    "story": "ABC-110",
    "tickets": []
   },
   "moves": []
  },
  "a key in two repos": {
   "board": {
    "bar": {
     "done": 15,
     "now": 2,
     "segments": {
      "<items>": {
       "1": {
        "steps": 8
       }
      }
     },
     "total": 24
    },
    "counts": {
     "open_prs": 5,
     "percent": 63
    },
    "legend": {
     "<items>": {
      "0": {
       "count": 2
      }
     }
    },
    "news": {
     "open": [
      "https://github.example/acme/acme-platform/pull/353",
      "https://github.example/acme/acme-invoices/pull/152",
      "https://github.example/acme/acme-platform/pull/360"
     ]
    },
    "sig": "e67ee3a7ed291f3358f8a7b12d0cebf873cb32c8250ffb51b7aae73ff6608de1",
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
        "title": "Letter preview and optional language in InvoiceMailed",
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
        "title": "Display language from invoices.language",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-platform/pull/360"
       }
      ],
      "repo": "acme-platform"
     }
    ],
    "status": "ABC-100 · 15/24 · 101 approved · 102 CI running · 102 platform CI running · 103 waits for #353",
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
        "title": "Add optional language to InvoiceMailed",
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
      "title": "Letter preview and optional language in InvoiceMailed",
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
        "ci": "CI 507112: 1 passed, 1 running · 1 optional check failed",
        "ci_failed": [],
        "ci_optional": 1,
        "ci_state": "running",
        "comments": 0,
        "follow": false,
        "number": 152,
        "state": "OPEN",
        "status": "CI running",
        "threads": 0,
        "title": "Display language from invoices.language",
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
        "fact": "full reactor run green: 2051 tests",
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
      "title": "Display language from invoices.language",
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
        "ci": "CI 507112: 1 running",
        "ci_failed": [],
        "ci_optional": 0,
        "ci_state": "running",
        "comments": 0,
        "follow": false,
        "number": 360,
        "state": "OPEN",
        "status": "CI running",
        "threads": 0,
        "title": "Letter half",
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
      "title": "Display language from invoices.language",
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
        "text": "AC 2: first email → `InvoiceMailed.language` 0, `invoices.language` 0"
       },
       {
        "box": false,
        "n": 3,
        "text": "AC 3: reminder at 1 → mailed again with 1"
       },
       {
        "box": false,
        "n": 4,
        "text": "AC 4: a bounced letter → nothing mailed (a bounce prints nothing, so the page can never differ from the label)"
       },
       {
        "box": false,
        "n": 5,
        "text": "AC 5: `page_count` = invoice pages, never the language"
       },
       {
        "box": false,
        "n": 1,
        "text": "AC 1 (needs release): `InvoiceMailed` letter carries an optional footer; a letter without it prints"
       },
       {
        "box": false,
        "n": 6,
        "text": "AC 6: `InvoiceBinned` letter carries no `language`"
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
      "next": "bump letters.version 0.4.18 → 0.4.20 once released",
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
        "fact": "full build green (worktree, 102 + 103): 2060 tests",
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
      "title": "Tests: language fallback and odd alphabets",
      "tone": "amber",
      "version": "0.4.20",
      "waits": "#353 to merge, then the 0.4.20 release",
      "where": ""
     }
    ]
   }
  },
  "a key with no story": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "b09ba5a585c3cba23e8b032ff7d6b7387185b354f6fbf598bbb56d38166e3435",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      }
     }
    },
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "ABC-999 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "ABC-999 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "moves": null
  },
  "a linked PR merged and deployed": {
   "jira": {
    "tickets": {
     "<items>": {
      "4": {
       "prs": {
        "<items>": {
         "0": {
          "run": "https://github.example/acme/acme-ledger/actions/runs/950",
          "state": "deployed"
         }
        }
       }
      }
     }
    }
   }
  },
  "a linked PR merged and deployed, ABC-100": {
   "board": {
    "pinned": true,
    "sig": "4ea2742967d57293f54f1097cad14800e9aad13b1ecc34e6c6ee6fc06e0779b9"
   },
   "jira": {
    "tickets": {
     "<items>": {
      "4": {
       "prs": {
        "<items>": {
         "0": {
          "run": "https://github.example/acme/acme-ledger/actions/runs/950",
          "state": "deployed"
         }
        }
       }
      }
     }
    }
   },
   "moves": [
    "ABC-200's PR #44 in acme-ledger (Show the language on the ledger page) is merged into main, and its deploy run on main ended green. ABC-100 links ABC-200 as \"relates to\"."
   ]
  },
  "a linked ticket moved to Done": {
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
    "open": 1,
    "tickets": {
     "<items>": {
      "2": {
       "closed": true,
       "status": "Done",
       "tone": "dim",
       "updated": "2026-10-07T10:00:00+0000"
      },
      "4": {
       "closed": true,
       "status": "Done",
       "tone": "dim",
       "updated": "2026-10-07T10:00:00+0000"
      }
     }
    }
   }
  },
  "a linked ticket moved to Done, ABC-100": {
   "board": {
    "pinned": true,
    "sig": "4ea2742967d57293f54f1097cad14800e9aad13b1ecc34e6c6ee6fc06e0779b9"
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
    "open": 1,
    "tickets": {
     "<items>": {
      "2": {
       "closed": true,
       "status": "Done",
       "tone": "dim",
       "updated": "2026-10-07T10:00:00+0000"
      },
      "4": {
       "closed": true,
       "status": "Done",
       "tone": "dim",
       "updated": "2026-10-07T10:00:00+0000"
      }
     }
    }
   },
   "moves": [
    "ABC-200 (Template of the language) moved from In QA to Done, by qa.one. ABC-100 links ABC-200 as \"relates to\"."
   ]
  },
  "a new ticket": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "no_story": [],
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "b78df324ce63d055c7aafc4e716edd4576d3ebda9f2e75c4f4e8b9240d90df9c",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
   },
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "a new ticket, ABC-100": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": []
    },
    "branch": "main",
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1
    },
    "legend": [
     {
      "count": 3,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "no_story": [],
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "4 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "0befdda4b7b5bc510762b69cfe7c45a50b57944fe9b4cb384429002008b85c3f",
    "stack": [],
    "status": "ABC-100 · 0/18",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "shown": true,
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": {
     "work": ""
    },
    "subtasks": {
     "<items>": {
      "0": {
       "active": false,
       "brief": "",
       "done": 0,
       "group": "to do",
       "has_branch": false,
       "next": "",
       "pr": null,
       "prs": [],
       "repo": "/work/acme-invoices",
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "todo"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "dim",
       "where": ""
      },
      "1": {
       "active": false,
       "base": "",
       "brief": "",
       "current": false,
       "done": 0,
       "group": "to do",
       "has_branch": false,
       "next": "",
       "now": 0,
       "pr": null,
       "prs": [],
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "todo"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "fact": "",
          "state": "todo"
         },
         "3": {
          "fact": "",
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         },
         "5": {
          "fact": ""
         }
        }
       },
       "tone": "dim"
      },
      "2": {
       "acs": [],
       "base": "",
       "brief": "",
       "done": 0,
       "drafted": false,
       "group": "to do",
       "next": "",
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "fact": "",
          "state": "todo"
         },
         "5": {
          "fact": ""
         }
        }
       },
       "tone": "dim",
       "version": "",
       "waits": ""
      }
     }
    },
    "waits": ""
   },
   "moves": [],
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "a new ticket, ABC-100, planned Architecture": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": []
    },
    "branch": "main",
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 3
    },
    "legend": [
     {
      "count": 3,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "news": {
     "open": []
    },
    "next": "Survey the repo",
    "no_story": [],
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "4 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "skipped"
       },
       "2": {
        "fact": "checked"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "cad1e21c5ecc5d0a8dc6bde7b06d399d70cc0a058ebc251728f5a04cc4b77dbe",
    "stack": [],
    "status": "ABC-100 · 0/18",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "shown": true,
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": {
     "work": ""
    },
    "subtasks": {
     "<items>": {
      "0": {
       "active": false,
       "brief": "",
       "done": 0,
       "group": "to do",
       "has_branch": false,
       "next": "",
       "pr": null,
       "prs": [],
       "repo": "/work/acme-invoices",
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "todo"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "dim",
       "where": ""
      },
      "1": {
       "active": false,
       "base": "",
       "brief": "",
       "current": false,
       "done": 0,
       "group": "to do",
       "has_branch": false,
       "next": "",
       "now": 0,
       "pr": null,
       "prs": [],
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "todo"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "fact": "",
          "state": "todo"
         },
         "3": {
          "fact": "",
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         },
         "5": {
          "fact": ""
         }
        }
       },
       "tone": "dim"
      },
      "2": {
       "acs": [],
       "base": "",
       "brief": "",
       "done": 0,
       "drafted": false,
       "group": "to do",
       "next": "",
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "fact": "",
          "state": "todo"
         },
         "5": {
          "fact": ""
         }
        }
       },
       "tone": "dim",
       "version": "",
       "waits": ""
      }
     }
    },
    "waits": ""
   },
   "moves": [],
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "a new ticket, steps a session was seen doing": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": []
    },
    "branch": "main",
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 3
    },
    "legend": [
     {
      "count": 3,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "news": {
     "open": []
    },
    "next": "Survey the repo",
    "no_story": [],
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "4 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "skipped"
       },
       "2": {
        "fact": "checked"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "cad1e21c5ecc5d0a8dc6bde7b06d399d70cc0a058ebc251728f5a04cc4b77dbe",
    "stack": [],
    "status": "ABC-100 · 0/18",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "shown": true,
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": {
     "work": ""
    },
    "subtasks": {
     "<items>": {
      "0": {
       "active": false,
       "brief": "",
       "done": 0,
       "group": "to do",
       "has_branch": false,
       "next": "",
       "pr": null,
       "prs": [],
       "repo": "/work/acme-invoices",
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "todo"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "dim",
       "where": ""
      },
      "1": {
       "active": false,
       "base": "",
       "brief": "",
       "current": false,
       "done": 0,
       "group": "to do",
       "has_branch": false,
       "next": "",
       "now": 0,
       "pr": null,
       "prs": [],
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "todo"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "fact": "",
          "state": "todo"
         },
         "3": {
          "fact": "",
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         },
         "5": {
          "fact": ""
         }
        }
       },
       "tone": "dim"
      },
      "2": {
       "acs": [],
       "base": "",
       "brief": "",
       "done": 0,
       "drafted": false,
       "group": "to do",
       "next": "",
       "state": "to do",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "fact": "",
          "state": "todo"
         },
         "5": {
          "fact": ""
         }
        }
       },
       "tone": "dim",
       "version": "",
       "waits": ""
      }
     }
    },
    "waits": ""
   },
   "moves": [],
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "a repo beside": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "ad3645fb938f4832d8f1a8a5b138b4b7ff71316a1a6ca21c81c3b5bae099d9b4",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   }
  },
  "a repo beside, ABC-100": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "pinned": true,
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "a534416d2c05e2b102a0eec49a142e908fa1e7cbe5bc7bf4fad7c03883737efa",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   },
   "moves": []
  },
  "a repo beside, ABC-102": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "pinned": true,
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "a534416d2c05e2b102a0eec49a142e908fa1e7cbe5bc7bf4fad7c03883737efa",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   },
   "moves": []
  },
  "a repo beside, ABC-110": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 12
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 2
    },
    "legend": [
     {
      "count": 2,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-111": "INV-8-invoices",
      "ABC-112": "INV-8-invoices"
     },
     "own": "INV-8-invoices"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "2 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "7837b31cfc9d1a1536c23c3715f72db50c90940c7d595108675e520a5f15e12c",
    "stack": [],
    "status": "ABC-110 · 0/12",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      },
      "1": {
       "shown": true
      }
     }
    },
    "story": {
     "code": "INV-8",
     "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
     "key": "ABC-110",
     "title": "Gift Notes Name the Invoice They Correct",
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
      "title": "Gift note signatures.",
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
    "open": 0,
    "story": "ABC-110",
    "tickets": []
   },
   "moves": []
  },
  "a repo beside, no number in the title": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
    "names": {
     "due": "ABC-100-invoices",
     "keys": {
      "ABC-100": "ABC-100-invoices",
      "ABC-101": "ABC-100-invoices",
      "ABC-102": "ABC-100-invoices",
      "ABC-103": "ABC-100-invoices"
     },
     "own": "ABC-100-invoices"
    },
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "6b4389c2df06df96dd9a6e2136f0a4026b23976493ed0c14e06b2b3b64242cb3",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "stories": {
     "<items>": {
      "0": {
       "title": "InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": {
     "code": ""
    },
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   }
  },
  "a repo beside, no number in the title, ABC-100": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
    "names": {
     "due": "ABC-100-invoices",
     "keys": {
      "ABC-100": "ABC-100-invoices",
      "ABC-101": "ABC-100-invoices",
      "ABC-102": "ABC-100-invoices",
      "ABC-103": "ABC-100-invoices"
     },
     "own": "ABC-100-invoices"
    },
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "pinned": true,
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "1defd453d285a5ec4fcb94e3570ebbf87bd0bbb2a27fef71acbe6e7f29035082",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "stories": {
     "<items>": {
      "0": {
       "title": "InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": {
     "code": ""
    },
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   },
   "moves": []
  },
  "a required check green again": {
   "board": {
    "news": {
     "ci": [
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 5630c9f stale-main green",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): stale-main on 5630c9f: green",
       "quiet": true
      },
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 5630c9f test green",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): test on 5630c9f: green",
       "quiet": true
      }
     ]
    },
    "sig": "580ec3d0a2c5fc959c41f40db5dc090157e17a9157612b466cd23f4332d79f29",
    "subtasks": {
     "<items>": {
      "1": {
       "prs": {
        "<items>": {
         "0": {
          "ci": "CI 507112: 2 passed, 1 running · 1 optional check failed"
         }
        }
       }
      }
     }
    }
   }
  },
  "a required check red": {
   "board": {
    "attention": [
     {
      "key": "ABC-102",
      "number": 152,
      "status": "CI failed",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     }
    ],
    "bar": {
     "now": 0,
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "news": {
     "ci": [
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 5630c9f stale-main green",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): stale-main on 5630c9f: green",
       "quiet": true
      },
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 5630c9f test red",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): test on 5630c9f: red (https://github.example/acme/acme-invoices/actions/runs/7/job/9)"
      }
     ]
    },
    "next": "Fix CI on PR #152 (test) (ABC-102)",
    "sig": "b3b057adbc55e31aebf8616a539b49a83509702af70d70034f63b8eccbf7e6fc",
    "status": "ABC-100 · 11/18 · 101 approved · 102 CI failed · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "CI failed",
       "group": "needs you",
       "next": "Fix CI on PR #152 (test)",
       "now": 0,
       "prs": {
        "<items>": {
         "0": {
          "ci": "CI 507112: 1 passed, 1 running, 1 failed (test) · 1 optional check failed",
          "ci_failed": [
           "test"
          ],
          "ci_state": "failed",
          "status": "CI failed",
          "todo": "Fix CI on PR #152 (test)",
          "tone": "red"
         }
        }
       },
       "state": "CI failed · PR #152",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #152 into feature/ABC-99 · CI failed",
          "state": "failed"
         }
        }
       },
       "tone": "red"
      }
     }
    }
   }
  },
  "a required check red, a PR merged": {
   "board": {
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
     "segments": {
      "<items>": {
       "0": {
        "steps": 6
       },
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "counts": {
     "open_prs": 3,
     "percent": 67
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      },
      "2": {
       "label": "merged"
      }
     }
    },
    "news": {
     "ci": [
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 5630c9f stale-main green",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): stale-main on 5630c9f: green",
       "quiet": true
      },
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 5630c9f test red",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): test on 5630c9f: red (https://github.example/acme/acme-invoices/actions/runs/7/job/9)"
      }
     ],
     "merged": [
      {
       "key": "https://github.example/acme/acme-platform/pull/353",
       "line": "PR #353 in acme-platform (ABC-101: Add optional language to InvoiceMailed) is merged into main. ABC-103 waited for it."
      }
     ],
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "next": "Fix CI on PR #152 (test) (ABC-102)",
    "sig": "6b840221b023bc31206dac65e259e9b859336169d6bf6d13a254dd6ecf96b03a",
    "stack": {
     "<items>": {
      "0": {
       "nodes": {
        "<items>": {
         "0": {
          "number": null,
          "url": ""
         }
        }
       }
      }
     }
    },
    "status": "ABC-100 · 12/18 · 102 CI failed · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "active": false,
       "brief": "merged",
       "done": 6,
       "group": "merged",
       "next": "",
       "pr": {
        "state": "MERGED"
       },
       "prs": {
        "<items>": {
         "0": {
          "approvals": 0,
          "ci": "",
          "ci_state": "",
          "state": "MERGED",
          "status": "merged",
          "todo": ""
         }
        }
       },
       "state": "merged · PR #353",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #353 into main"
         },
         "5": {
          "fact": "#353 merged ",
          "state": "done"
         }
        }
       }
      },
      "1": {
       "brief": "CI failed",
       "group": "needs you",
       "next": "Fix CI on PR #152 (test)",
       "now": 0,
       "prs": {
        "<items>": {
         "0": {
          "ci": "CI 507112: 1 passed, 1 running, 1 failed (test) · 1 optional check failed",
          "ci_failed": [
           "test"
          ],
          "ci_state": "failed",
          "status": "CI failed",
          "todo": "Fix CI on PR #152 (test)",
          "tone": "red"
         }
        }
       },
       "state": "CI failed · PR #152",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #152 into feature/ABC-99 · CI failed",
          "state": "failed"
         }
        }
       },
       "tone": "red"
      }
     }
    }
   }
  },
  "a session cleared as ABC-100, a thread": {
   "board": {
    "attention": [
     {
      "key": "ABC-102",
      "number": 152,
      "status": "1 comment",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     }
    ],
    "bar": {
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "me": {
     "sessionId": "s-cleared"
    },
    "news": {
     "comments": [
      {
       "key": "C1",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
      }
     ]
    },
    "next": "Answer 1 comment on PR #152 (ABC-102)",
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
    "sig": "968aba37b70fa95b1e77d6ae553c3ad9cace7aa95fc26bd6ebd89496a0c8102c",
    "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
    "stories": {
     "<items>": {
      "0": {
       "sessions": [
        "ABC-103 tests",
        "ABC-100"
       ]
      }
     }
    },
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "1 comment",
       "group": "needs you",
       "next": "Answer 1 comment on PR #152",
       "prs": {
        "<items>": {
         "0": {
          "comments": 1,
          "status": "1 comment",
          "threads": 1,
          "todo": "Answer 1 comment on PR #152",
          "tone": "red"
         }
        }
       },
       "state": "1 comment · PR #152",
       "tone": "red"
      }
     }
    }
   }
  },
  "a session cleared as ABC-100, a thread, ABC-100": {
   "board": {
    "attention": [
     {
      "key": "ABC-102",
      "number": 152,
      "status": "1 comment",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     }
    ],
    "bar": {
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "me": {
     "sessionId": "s-cleared"
    },
    "news": {
     "comments": [
      {
       "key": "C1",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
      }
     ]
    },
    "next": "Answer 1 comment on PR #152 (ABC-102)",
    "pinned": true,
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
    "sig": "b2339adfebf016aa80bdcc8c182dce814ffe78139c1fe12748eb4e3c44cb116a",
    "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
    "stories": {
     "<items>": {
      "0": {
       "sessions": [
        "ABC-103 tests",
        "ABC-100"
       ]
      }
     }
    },
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "1 comment",
       "group": "needs you",
       "next": "Answer 1 comment on PR #152",
       "prs": {
        "<items>": {
         "0": {
          "comments": 1,
          "status": "1 comment",
          "threads": 1,
          "todo": "Answer 1 comment on PR #152",
          "tone": "red"
         }
        }
       },
       "state": "1 comment · PR #152",
       "tone": "red"
      }
     }
    }
   },
   "moves": []
  },
  "a session cleared as INV-8, a repo beside": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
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
    "sig": "9e3bcbdb8a66f889721d414a226c26a4aab539235897bd0b3fbd9d3dada5e088",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "stories": {
     "<items>": {
      "0": {
       "sessions": [
        "ABC-103 tests",
        "ABC-100"
       ]
      }
     }
    },
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   }
  },
  "a session cleared as INV-8, a repo beside, ABC-110": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 12
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 2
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
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-111": "INV-8-invoices",
      "ABC-112": "INV-8-invoices"
     },
     "own": "INV-8-invoices"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "2 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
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
    "sig": "238f3f079f83c27798feeddf7aced01288a6a7570644395171ffc35c3277447c",
    "stack": [],
    "status": "ABC-110 · 0/12",
    "stories": {
     "<items>": {
      "0": {
       "sessions": [
        "ABC-103 tests",
        "ABC-100"
       ],
       "shown": false
      },
      "1": {
       "shown": true
      }
     }
    },
    "story": {
     "code": "INV-8",
     "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
     "key": "ABC-110",
     "title": "Gift Notes Name the Invoice They Correct",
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
      "title": "Gift note signatures.",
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
    "open": 0,
    "story": "ABC-110",
    "tickets": []
   },
   "moves": []
  },
  "a session cleared, a thread": {
   "board": {
    "attention": [
     {
      "key": "ABC-102",
      "number": 152,
      "status": "1 comment",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     }
    ],
    "bar": {
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "me": {
     "name": "INV-7-invoices",
     "sessionId": "s-cleared"
    },
    "news": {
     "comments": [
      {
       "key": "C1",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
      }
     ]
    },
    "next": "Answer 1 comment on PR #152 (ABC-102)",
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
    "sig": "1d3677f78ece13551786fcee0a473020a7d25546fd79bdf59b197ecb222469dc",
    "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
    "stories": {
     "<items>": {
      "0": {
       "sessions": [
        "ABC-103 tests",
        "ABC-100"
       ]
      }
     }
    },
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "1 comment",
       "group": "needs you",
       "next": "Answer 1 comment on PR #152",
       "prs": {
        "<items>": {
         "0": {
          "comments": 1,
          "status": "1 comment",
          "threads": 1,
          "todo": "Answer 1 comment on PR #152",
          "tone": "red"
         }
        }
       },
       "state": "1 comment · PR #152",
       "tone": "red"
      }
     }
    }
   }
  },
  "a session named ABC-130, a repo beside": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
     "name": "ABC-130"
    },
    "names": {
     "due": "ABC-130-invoices"
    },
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "75e92c6b40c8f19196f07113c537363eb6e3615038ae7816ad12759acf3ab74a",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   }
  },
  "a session named INV-7, a repo beside": {
   "board": {
    "approved": [],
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
     ]
    },
    "counts": {
     "open_prs": 3,
     "percent": 33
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
     "name": "INV-7"
    },
    "names": {
     "due": "INV-7-invoices"
    },
    "news": {
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "ffcdfa1028e5d95da18a6e532c5fe7051d497d8f3735b6807fd6217b60ff7549",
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
        "title": "Display language from invoices.language",
        "url": "https://github.example/acme/acme-invoices/pull/152"
       }
      ],
      "repo": "acme-invoices"
     }
    ],
    "status": "ABC-100 · 6/18 · 101 no branch · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "no branch",
       "done": 0,
       "group": "running",
       "has_branch": false,
       "next": "platform PR: optional language (integer, minimum 0) on InvoiceMailed.json + CHANGELOG entry",
       "now": 1,
       "pr": null,
       "prs": [],
       "repo": null,
       "state": "no branch",
       "steps": {
        "<items>": {
         "0": {
          "fact": "no branch yet",
          "state": "now"
         },
         "1": {
          "fact": "",
          "state": "todo"
         },
         "2": {
          "state": "todo"
         },
         "3": {
          "state": "todo"
         },
         "4": {
          "fact": "",
          "state": "todo"
         }
        }
       },
       "tone": "blue"
      }
     }
    }
   }
  },
  "a session named INV-8 on main, a repo beside": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "me": {
     "name": "INV-8"
    },
    "names": {
     "due": "INV-8-invoices",
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "no_story": [],
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "ab4c1c32d8631dfca7d7d0546ce2159f23d38b4a3d52433f36f035f4327f5461",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "This branch has no ticket key. Check out a ticket's branch, or type /ticketboard with a key."
   },
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "a thread": {
   "board": {
    "attention": [
     {
      "key": "ABC-102",
      "number": 152,
      "status": "1 comment",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     }
    ],
    "bar": {
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "news": {
     "comments": [
      {
       "key": "C1",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
      }
     ]
    },
    "next": "Answer 1 comment on PR #152 (ABC-102)",
    "sig": "eff48191eed63774e9c9feba6fbd5ca2c396dc8bb89a32863ff7ec16464d1333",
    "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "1 comment",
       "group": "needs you",
       "next": "Answer 1 comment on PR #152",
       "prs": {
        "<items>": {
         "0": {
          "comments": 1,
          "status": "1 comment",
          "threads": 1,
          "todo": "Answer 1 comment on PR #152",
          "tone": "red"
         }
        }
       },
       "state": "1 comment · PR #152",
       "tone": "red"
      }
     }
    }
   }
  },
  "a thread, session named plan-ABC-100-invoices": {
   "board": {
    "attention": [
     {
      "key": "ABC-102",
      "number": 152,
      "status": "1 comment",
      "url": "https://github.example/acme/acme-invoices/pull/152"
     }
    ],
    "bar": {
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "me": {
     "name": "plan-ABC-100-invoices"
    },
    "news": {
     "comments": null
    },
    "next": "Answer 1 comment on PR #152 (ABC-102)",
    "sig": "265d546033119215b956476a229d45bc0954d0dfefdec3b3be56330a82312ff7",
    "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "1 comment",
       "group": "needs you",
       "next": "Answer 1 comment on PR #152",
       "prs": {
        "<items>": {
         "0": {
          "comments": 1,
          "status": "1 comment",
          "threads": 1,
          "todo": "Answer 1 comment on PR #152",
          "tone": "red"
         }
        }
       },
       "state": "1 comment · PR #152",
       "tone": "red"
      }
     }
    }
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
     "summary": "1 CI running · 1 drafted · 1 untested · 1 ignored",
     "table": true,
     "total": 3
    },
    "sig": "3672ecd2b1173883c8edbd950a08549da5365c6abc1c8717c7cb8c463a353bb9"
   }
  },
  "an export of ABC-500 saved": {
   "board": {
    "names": {
     "keys": {
      "ABC-500": "ABC-500-invoices"
     }
    },
    "sig": "a970962905f3adf1627c2d2b0c75952233549e5a421fca5b5f69573d427cc027",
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
      "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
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
      "title": "INV-8: Gift Notes Name the Invoice They Correct"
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
      "title": "INV-9: Refund Notes Carry Their Stamps"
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
    ]
   }
  },
  "an export of ABC-500 saved, ABC-500": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 6
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 0
    },
    "legend": [
     {
      "count": 1,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-500": "ABC-500-invoices"
     },
     "own": "ABC-500-invoices"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "1 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "411ca02e65eee0374d610c1e955e84244cc4c895069b90e2e2112db838d7a748",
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
      "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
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
      "title": "INV-8: Gift Notes Name the Invoice They Correct"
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
      "title": "INV-9: Refund Notes Carry Their Stamps"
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
    "open": 0,
    "story": "ABC-500",
    "tickets": []
   },
   "moves": []
  },
  "away": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": "<gone>",
    "news": "<gone>",
    "next": "<gone>",
    "no_story": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "repo": "<gone>",
    "service": "<gone>",
    "sessions": "<gone>",
    "sig": "0d00bd131d9fcf5117047ec5e4b6556668ba2fd058c8dba1e5a1f870f436c23c",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": "<gone>",
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
   },
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, ABC-100": {
   "board": {
    "away": true,
    "names": {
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
    "pinned": true,
    "repo": "architecture",
    "sig": "f649c739d42410add91ba727fa29c23464dde9cf289ddfeb8a34d301bceba76e"
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, ABC-110": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "away": true,
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 12
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 2
    },
    "legend": [
     {
      "count": 2,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-100": "INV-7-architecture",
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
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
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "2 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "repo": "architecture",
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "1305431a5a91a18c2cb80a43226952b30e119a326aadfc2b828c0c5e6643eadc",
    "stack": [],
    "status": "ABC-110 · 0/12",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      },
      "1": {
       "shown": true
      }
     }
    },
    "story": {
     "code": "INV-8",
     "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
     "key": "ABC-110",
     "title": "Gift Notes Name the Invoice They Correct",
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
      "title": "Gift note signatures.",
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
    "open": 0,
    "story": "ABC-110",
    "tickets": []
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, ABC-140": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "away": true,
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 6
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 0
    },
    "legend": [
     {
      "count": 1,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-100": "INV-7-architecture",
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-110": "INV-8-architecture",
      "ABC-130": "ABC-130-architecture",
      "ABC-140": "INV-9-architecture"
     },
     "own": "INV-9-architecture",
     "repo": "architecture"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "1 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "repo": "architecture",
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "aa43e03d64989761638dc07efa9c990e9de00d2bccf1e91a0815aeb6bb14ba9b",
    "stack": [],
    "status": "ABC-140 · 0/6",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      },
      "2": {
       "shown": true
      }
     }
    },
    "story": {
     "code": "INV-9",
     "folder": "/fixture/tickets/acme-invoices/ABC-140",
     "key": "ABC-140",
     "title": "Refund Notes Carry Their Stamps",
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
      "title": "INV-9: Refund Notes Carry Their Stamps",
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
    "open": 0,
    "story": "ABC-140",
    "tickets": []
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, ABC-500": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": "<gone>",
    "news": "<gone>",
    "next": "<gone>",
    "no_story": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "repo": "<gone>",
    "service": "<gone>",
    "sessions": "<gone>",
    "sig": "65b89a8db7c75f475d8d66321b99bc40c1e6867958ff2a99ed492f5d0f9c9da3",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": "<gone>",
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, PR merged": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": "<gone>",
    "news": "<gone>",
    "next": "<gone>",
    "no_story": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "repo": "<gone>",
    "service": "<gone>",
    "sessions": "<gone>",
    "sig": "0d00bd131d9fcf5117047ec5e4b6556668ba2fd058c8dba1e5a1f870f436c23c",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": "<gone>",
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
   },
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, PR merged, ABC-100": {
   "board": {
    "approved": [],
    "away": true,
    "bar": {
     "done": 12,
     "segments": {
      "<items>": {
       "0": {
        "steps": 6
       }
      }
     }
    },
    "counts": {
     "open_prs": 3,
     "percent": 67
    },
    "legend": {
     "<items>": {
      "2": {
       "label": "merged"
      }
     }
    },
    "names": {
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
     "merged": [
      {
       "key": "https://github.example/acme/acme-platform/pull/353",
       "line": "PR #353 in acme-platform (ABC-101: Add optional language to InvoiceMailed) is merged into main. ABC-103 waited for it."
      }
     ],
     "open": [
      "https://github.example/acme/acme-invoices/pull/152"
     ]
    },
    "pinned": true,
    "repo": "architecture",
    "sig": "1d557f33f6dbfc2b1406e2c250b9b66e0de47eba90246b0da7d113a8cc91bda7",
    "stack": {
     "<items>": {
      "0": {
       "nodes": {
        "<items>": {
         "0": {
          "number": null,
          "url": ""
         }
        }
       }
      }
     }
    },
    "status": "ABC-100 · 12/18 · 102 CI running · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "active": false,
       "brief": "merged",
       "done": 6,
       "group": "merged",
       "next": "",
       "pr": {
        "state": "MERGED"
       },
       "prs": {
        "<items>": {
         "0": {
          "approvals": 0,
          "ci": "",
          "ci_state": "",
          "state": "MERGED",
          "status": "merged",
          "todo": ""
         }
        }
       },
       "state": "merged · PR #353",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #353 into main"
         },
         "5": {
          "fact": "#353 merged ",
          "state": "done"
         }
        }
       }
      }
     }
    }
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, a thread": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": "<gone>",
    "news": "<gone>",
    "next": "<gone>",
    "no_story": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "repo": "<gone>",
    "service": "<gone>",
    "sessions": "<gone>",
    "sig": "0d00bd131d9fcf5117047ec5e4b6556668ba2fd058c8dba1e5a1f870f436c23c",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": "<gone>",
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "acme-architecture has no tickets folder in /fixture/tickets. Type /ticketboard with a ticket key, such as ABC-123."
   },
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, a thread, ABC-100": {
   "board": {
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
     "segments": {
      "<items>": {
       "1": {
        "tone": "red"
       }
      }
     }
    },
    "legend": {
     "<items>": {
      "0": {
       "label": "needs you",
       "tone": "red"
      }
     }
    },
    "names": {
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
     "comments": [
      {
       "key": "C1",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): review thread by rev.one on src/Invoice.kt:42: \"Why null?\" (thread T1, https://github.example/c1)"
      }
     ]
    },
    "next": "Answer 1 comment on PR #152 (ABC-102)",
    "pinned": true,
    "repo": "architecture",
    "sig": "93a8b06666a7002f79d815a299ccf8dd9225d48dd35e43a3d49c7a56c6ad62be",
    "status": "ABC-100 · 11/18 · 101 approved · 102 1 comment · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "1 comment",
       "group": "needs you",
       "next": "Answer 1 comment on PR #152",
       "prs": {
        "<items>": {
         "0": {
          "comments": 1,
          "status": "1 comment",
          "threads": 1,
          "todo": "Answer 1 comment on PR #152",
          "tone": "red"
         }
        }
       },
       "state": "1 comment · PR #152",
       "tone": "red"
      }
     }
    }
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "away, no repo beside": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": "<gone>",
    "news": "<gone>",
    "next": "<gone>",
    "no_story": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "repo": "<gone>",
    "service": "<gone>",
    "sessions": "<gone>",
    "sig": "4eda7b912e6362bd6d4245eee96bfb7b1bd0c213c8b16934bb721834de3258e7",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": "<gone>",
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "ABC-100 belongs to acme-invoices, and no repo of that name is beside acme-architecture."
   },
   "moves": [],
   "probe": {
    "away": true,
    "branch": "<gone>",
    "key": null,
    "service": "acme-architecture"
   }
  },
  "changes asked on a PR": {
   "board": {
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
     ]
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
    "news": {
     "ci": [
      {
       "key": "https://github.example/acme/acme-invoices/pull/152 3a85a20 build red",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): build on 3a85a20: red"
      }
     ],
     "comments": [
      {
       "key": "T1",
       "line": "PR #152 in acme-invoices (ABC-102: Display language from invoices.language): review thread by rev.one on src/A.kt:3: \"Why null?\" (thread C1, https://github.example/c1)"
      }
     ]
    },
    "next": "Fix CI on PR #152 (build) (ABC-102)",
    "sig": "9d02efb3d1fcbb62d88eb011db4b6357a1172a0526f8b4bc74927ef3899da64c",
    "status": "ABC-100 · 11/18 · 101 in review · 102 CI failed · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "0": {
       "brief": "in review",
       "group": "waiting",
       "next": "Get PR #353 reviewed",
       "prs": {
        "<items>": {
         "0": {
          "approvals": 0,
          "ci": "",
          "ci_state": "",
          "status": "in review",
          "todo": "Get PR #353 reviewed",
          "tone": "amber"
         }
        }
       },
       "state": "in review · PR #353",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #353 into main"
         }
        }
       },
       "tone": "amber"
      },
      "1": {
       "brief": "CI failed",
       "group": "needs you",
       "next": "Fix CI on PR #152 (build)",
       "now": 0,
       "prs": {
        "<items>": {
         "0": {
          "changes": 1,
          "ci": "CI 507112: 1 running, 1 failed (build)",
          "ci_failed": [
           "build"
          ],
          "ci_optional": 0,
          "ci_state": "failed",
          "comments": 1,
          "status": "CI failed",
          "threads": 1,
          "todo": "Fix CI on PR #152 (build)",
          "tone": "red"
         }
        }
       },
       "state": "CI failed · PR #152",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #152 into feature/ABC-99 · CI failed",
          "state": "failed"
         }
        }
       },
       "tone": "red"
      }
     }
    }
   }
  },
  "jira is read apart": {},
  "jira is read apart, ABC-100": {
   "board": {
    "pinned": true,
    "sig": "4ea2742967d57293f54f1097cad14800e9aad13b1ecc34e6c6ee6fc06e0779b9"
   },
   "moves": null
  },
  "jira is read apart, ABC-102": {
   "board": {
    "pinned": true,
    "sig": "4ea2742967d57293f54f1097cad14800e9aad13b1ecc34e6c6ee6fc06e0779b9"
   },
   "moves": null
  },
  "jira is read apart, ABC-110": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 12
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 2
    },
    "legend": [
     {
      "count": 2,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>",
      "ABC-111": "INV-8-invoices",
      "ABC-112": "INV-8-invoices"
     },
     "own": "INV-8-invoices"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "2 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "7837b31cfc9d1a1536c23c3715f72db50c90940c7d595108675e520a5f15e12c",
    "stack": [],
    "status": "ABC-110 · 0/12",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      },
      "1": {
       "shown": true
      }
     }
    },
    "story": {
     "code": "INV-8",
     "folder": "/fixture/tickets/acme-invoices/ABC-90/ABC-110",
     "key": "ABC-110",
     "title": "Gift Notes Name the Invoice They Correct",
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
      "title": "Gift note signatures.",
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
    "open": 0,
    "story": "ABC-110",
    "tickets": []
   },
   "moves": null
  },
  "jira is read apart, ABC-140": {
   "board": {
    "acceptance": {
     "groups": [],
     "summary": "",
     "total": 0
    },
    "approved": [],
    "bar": {
     "done": 0,
     "now": 0,
     "segments": [],
     "total": 6
    },
    "buttons": {
     "work": ""
    },
    "checks": [],
    "counts": {
     "open_prs": 0,
     "percent": 0,
     "planned": 1,
     "subtasks": 0
    },
    "legend": [
     {
      "count": 1,
      "label": "to do",
      "tone": "dim"
     }
    ],
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": "INV-9-invoices"
    },
    "news": {
     "open": []
    },
    "next": "Check the architecture",
    "pinned": true,
    "planning": {
     "done": false,
     "steps": {
      "<items>": {
       "0": {
        "fact": "1 XML exports, synced 1970-01-01 03:16"
       },
       "1": {
        "fact": "only when the ticket is not obvious",
        "state": "todo"
       },
       "2": {
        "state": "todo"
       },
       "3": {
        "state": "todo"
       },
       "4": {
        "state": "todo"
       },
       "5": {
        "fact": "not written yet",
        "state": "todo"
       }
      }
     }
    },
    "sessions": {
     "<items>": {
      "1": {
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
      "2": {
       "branch": "feature/ABC-101",
       "cwd": "/work/acme-platform",
       "for_s": 300,
       "name": "platform-chat",
       "pid": 102,
       "repo": "acme-platform",
       "sessionId": "s-platform",
       "socket": "/run/s/102.sock",
       "status": "idle"
      }
     }
    },
    "sig": "42005d55409802cf4d05ed32ffc9d50643ad7f62dc14f04c0e49671b0afc83bb",
    "stack": [],
    "status": "ABC-140 · 0/6",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      },
      "2": {
       "shown": true
      }
     }
    },
    "story": {
     "code": "INV-9",
     "folder": "/fixture/tickets/acme-invoices/ABC-140",
     "key": "ABC-140",
     "title": "Refund Notes Carry Their Stamps",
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
      "title": "INV-9: Refund Notes Carry Their Stamps",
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
    "open": 0,
    "story": "ABC-140",
    "tickets": []
   },
   "moves": null
  },
  "jira is read apart, ABC-500": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "3932725a7856727eb24ed8c98f5697a9f846bd941259981f0e81c36cf847ba12",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": {
     "<items>": {
      "0": {
       "shown": false
      }
     }
    },
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "ABC-500 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "moves": null
  },
  "no CI running": {
   "board": {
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
     ]
    },
    "counts": {
     "percent": 67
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
    "next": "Get PR #152 reviewed (ABC-102)",
    "sig": "4ab9b316e40ef89a324ffc916ec3932259af691e863b91665b13bcec81118574",
    "status": "ABC-100 · 12/18 · 101 approved · 102 in review · 103 waits for #353",
    "subtasks": {
     "<items>": {
      "1": {
       "brief": "in review",
       "done": 5,
       "group": "waiting",
       "next": "Get PR #152 reviewed",
       "now": 0,
       "prs": {
        "<items>": {
         "0": {
          "ci": "CI: 1 passed · 1 optional check failed",
          "ci_state": "passed",
          "status": "in review",
          "todo": "Get PR #152 reviewed",
          "tone": "amber"
         }
        }
       },
       "state": "in review · PR #152",
       "steps": {
        "<items>": {
         "4": {
          "fact": "PR #152 into feature/ABC-99 · CI passed",
          "state": "done"
         }
        }
       },
       "tone": "amber"
      }
     }
    }
   }
  },
  "no Jira login": {
   "jira": {
    "comments": [],
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "No Jira credentials."
   }
  },
  "no story on any branch": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "names": {
     "keys": {
      "ABC-101": "<gone>",
      "ABC-102": "<gone>",
      "ABC-103": "<gone>"
     },
     "own": ""
    },
    "news": "<gone>",
    "next": "<gone>",
    "no_story": [
     "feature/ABC-98"
    ],
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "sessions": "<gone>",
    "sig": "420a233e6e65970c9448de9cf58573a0d6cabda8756de590eab65ea9e77dea30",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": {
     "<items>": {
      "0": {
       "branches": [],
       "key": "ABC-140",
       "sessions": [],
       "shown": false,
       "status": "To Do",
       "subtasks": 0,
       "this": false,
       "title": "INV-9: Refund Notes Carry Their Stamps"
      },
      "1": {
       "branches": []
      },
      "2": {
       "key": "ABC-100",
       "sessions": [
        "ABC-103 tests"
       ],
       "status": "In Progress",
       "subtasks": 3,
       "title": "INV-7: InvoiceMailed Shows the Language It Is Sent In"
      }
     }
    },
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "ABC-98 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "ABC-98 has no story folder in /fixture/tickets. Save the export with the jira-ticket skill."
   },
   "probe": {
    "branch": "main",
    "key": null
   }
  },
  "outside git": {
   "board": {
    "acceptance": "<gone>",
    "approved": "<gone>",
    "attention": "<gone>",
    "bar": "<gone>",
    "branch": "<gone>",
    "buttons": "<gone>",
    "checks": "<gone>",
    "counts": "<gone>",
    "jira": "<gone>",
    "legend": "<gone>",
    "me": "<gone>",
    "names": "<gone>",
    "news": "<gone>",
    "next": "<gone>",
    "no_story": "<gone>",
    "now": "<gone>",
    "ok": false,
    "pinned": "<gone>",
    "planning": "<gone>",
    "repo": "<gone>",
    "service": "<gone>",
    "sessions": "<gone>",
    "sig": "d229745168a5973aeb9b1a9fe5ab433896c5a85e55388bbedb20c7f711f68611",
    "slack": "<gone>",
    "stack": "<gone>",
    "status": "<gone>",
    "stories": "<gone>",
    "story": "<gone>",
    "subtasks": "<gone>",
    "waits": "<gone>",
    "why": "/work/loose-folder is not a git repository. Open the board in a service repo."
   },
   "jira": {
    "comments": "<gone>",
    "events": [],
    "new": 0,
    "ok": false,
    "open": 0,
    "story": "<gone>",
    "tickets": [],
    "why": "/work/loose-folder is not a git repository. Open the board in a service repo."
   },
   "probe": {
    "branch": "<gone>",
    "key": null,
    "service": null
   }
  },
  "sessions of closed terminals": {
   "board": {
    "closed_terminals": 1,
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
    "sig": "fd52a1995d551f91be3b1f6aad7ae855a73d0c3f0d581c33690fe3937f92aa3f",
    "stories": {
     "<items>": {
      "0": {
       "sessions": [
        "ABC-103 tests",
        "acme-live"
       ]
      }
     }
    }
   }
  },
  "ten more sessions": {
   "board": {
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
    "sig": "5a57328286bf8a7b28bbd6d286afb8da7cd6d04768fb695e2eb77db1c059a2f5",
    "stories": {
     "<items>": {
      "0": {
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
       ]
      }
     }
    }
   }
  }
 }
}
