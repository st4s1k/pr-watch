// Written by tests/test_read.py --update: read.py --json on the API-3654 fixture.
export default {
 "ok": true,
 "now": "12:52",
 "service": "acme-orders",
 "branch": "feature/API-4272",
 "pinned": false,
 "story": {
  "key": "API-3654",
  "code": "ORD-022",
  "title": "OrderSettled Reports the Billing Generation It Reflects",
  "kind": "story",
  "folder": "FIXTURE/fixture/tickets/acme-orders/API-3654",
  "work": "FIXTURE/fixture/tickets/acme-orders/API-3654/WORK.md"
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
   "key": "API-4271",
   "title": "Apicurio dry-run and optional settleGeneration in OrderSettled",
   "where": "platform",
   "repo": "/Users/dev/Workspace/acme-platform",
   "current": false,
   "active": true,
   "group": "waiting",
   "tone": "amber",
   "state": "waits merge · PR #353",
   "brief": "waits merge",
   "steps": [
    {
     "name": "Branch",
     "state": "done",
     "fact": "feature/API-4271 from main"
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
     "fact": "PR #353 into main · CI: 3 passed"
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
     "title": "Add optional settleGeneration to OrderSettled",
     "follow": false,
     "ci": "CI: 3 passed",
     "branch": "feature/API-4271",
     "base": "main"
    }
   ],
   "branch": "feature/API-4271",
   "has_branch": true,
   "base": "",
   "drafted": false,
   "waits": "",
   "next": "review and merge PR #353",
   "acs": [],
   "version": ""
  },
  {
   "key": "API-4272",
   "title": "Publish settleGeneration from orders.settle_generation",
   "where": "",
   "repo": "/work/acme-orders",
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
     "fact": "feature/API-4272 from feature/API-4270"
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
     "fact": "full reactor green"
    },
    {
     "name": "Hand over",
     "state": "now",
     "fact": "PR #152 into feature/API-4270 · CI 402668: 3 passed, 1 running"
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
    "url": "https://github.example/acme/acme-orders/pull/152",
    "state": "OPEN"
   },
   "prs": [
    {
     "number": 152,
     "url": "https://github.example/acme/acme-orders/pull/152",
     "state": "OPEN",
     "title": "Publish settleGeneration from orders.settle_generation",
     "follow": false,
     "ci": "CI 402668: 3 passed, 1 running",
     "branch": "feature/API-4272",
     "base": "feature/API-4270"
    }
   ],
   "branch": "feature/API-4272",
   "has_branch": true,
   "base": "feature/API-4270",
   "drafted": false,
   "waits": "",
   "next": "CI on PR #152 finishes, then review",
   "acs": [],
   "version": ""
  },
  {
   "key": "API-4273",
   "title": "Tests: generation reporting and non-ordering",
   "where": "",
   "repo": "/work/acme-orders",
   "current": false,
   "active": false,
   "group": "waiting",
   "tone": "amber",
   "state": "drafted · waits #353",
   "brief": "waits #353",
   "steps": [
    {
     "name": "Branch",
     "state": "todo",
     "fact": "not cut yet, draft in draft-API-4273/"
    },
    {
     "name": "Code",
     "state": "done",
     "fact": "drafted in draft-API-4273/"
    },
    {
     "name": "Tests",
     "state": "done",
     "fact": "full build green (worktree, 4272 + 4273): 1023 tests"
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
     "fact": "after feature/API-4272 merges"
    }
   ],
   "done": 2,
   "now": 0,
   "pr": null,
   "prs": [],
   "branch": "feature/API-4273",
   "has_branch": false,
   "base": "feature/API-4272",
   "drafted": true,
   "waits": "#353 merge, then 0.1.60 release",
   "next": "bump event-schemas-models.version 0.1.58 → 0.1.60 once released (also brings 0.1.59 Brand fields)",
   "acs": [
    {
     "n": 2,
     "box": false,
     "text": "AC 2: first settle → `OrderSettled.settleGeneration` 0, `orders.settle_generation` 0"
    },
    {
     "n": 3,
     "box": false,
     "text": "AC 3: amend at 1 → republished with 1"
    },
    {
     "n": 4,
     "box": false,
     "text": "AC 4: redelivered event → nothing published (story text: \"reports the generation persisted\"; today a replay publishes nothing, so the field can never disagree with the row)"
    },
    {
     "n": 5,
     "box": false,
     "text": "AC 5: `ce_sequence` = order version, never the generation; no header carries it"
    },
    {
     "n": 1,
     "box": false,
     "text": "AC 1 (needs release): `OrderSettled` schema declares optional integer; a payload without it validates"
    },
    {
     "n": 6,
     "box": false,
     "text": "AC 6: `OrderVoided` schema declares no `settleGeneration`"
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
    "tone": "blue",
    "steps": 4
   },
   {
    "tone": "amber",
    "steps": 7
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
   "count": 2,
   "tone": "amber"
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
    "what": "tests drafted in API-4273",
    "need": ""
   },
   {
    "state": "waits",
    "mark": "○",
    "tone": "amber",
    "acs": "AC 1",
    "what": "OrderSettled schema declares optional integer",
    "need": "needs 0.1.60"
   }
  ]
 },
 "stack": [
  {
   "base": "main",
   "nodes": [
    {
     "branch": "feature/API-4268",
     "number": 149,
     "url": "https://github.example/acme/acme-orders/pull/149",
     "key": "API-4268",
     "mine": false,
     "title": ""
    },
    {
     "branch": "feature/API-4270",
     "number": 150,
     "url": "https://github.example/acme/acme-orders/pull/150",
     "key": "API-4270",
     "mine": false,
     "title": ""
    },
    {
     "branch": "feature/API-4272",
     "number": 152,
     "url": "https://github.example/acme/acme-orders/pull/152",
     "key": "API-4272",
     "mine": true,
     "title": "Publish settleGeneration from orders.settle_generation"
    }
   ]
  }
 ],
 "next": "CI on PR #152 finishes, then review (API-4272)",
 "waits": "API-4273 waits #353 merge, then 0.1.60 release",
 "channels": [
  {
   "name": "api-4271-schema",
   "sides": "orders ⇄ platform",
   "file": "FIXTURE/fixture/tickets/acme-orders/API-3654/CHANNEL-ORDERS-PLATFORM.md",
   "last": "12:21",
   "unanswered": []
  }
 ],
 "buttons": {
  "work": "FIXTURE/fixture/tickets/acme-orders/API-3654/WORK.md",
  "channel": "FIXTURE/fixture/tickets/acme-orders/API-3654/CHANNEL-ORDERS-PLATFORM.md"
 },
 "status": "API-3654 · 11/18 · 4271 waits merge · 4272 CI running · 4273 waits #353"
}
