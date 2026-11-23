// Written by tools/fixture.mjs from tests/fixture/{tickets,sessions,facts.json}: change those, then run it again.
export default {
 "files": {
  "/fixture/tickets/acme-invoices/ABC-100/ABC-100.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-100] INV-7: `InvoiceIssued` Reports the Revision It Reflects</title><key>ABC-100</key><summary>INV-7: `InvoiceIssued` Reports the Revision It Reflects</summary><type>Story</type><parent>ABC-90</parent><status>In Progress</status><assignee>dev.one</assignee><subtasks><subtask id=\"1\">ABC-101</subtask><subtask id=\"2\">ABC-102</subtask><subtask id=\"3\">ABC-103</subtask></subtasks></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-100/ABC-101.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-101] [BE] Schema dry-run and optional revision in InvoiceIssued</title><key>ABC-101</key><summary>[BE] Schema dry-run and optional revision in InvoiceIssued</summary><type>Sub-task</type><parent>ABC-100</parent><status>Open</status><assignee>dev.one</assignee><subtasks></subtasks></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-100/ABC-102.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-102] [BE] Publish revision from invoices.revision</title><key>ABC-102</key><summary>[BE] Publish revision from invoices.revision</summary><type>Sub-task</type><parent>ABC-100</parent><status>Open</status><assignee>dev.one</assignee><subtasks></subtasks></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-100/ABC-103.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-103] [BE] Tests: revision reporting and non-ordering</title><key>ABC-103</key><summary>[BE] Tests: revision reporting and non-ordering</summary><type>Sub-task</type><parent>ABC-100</parent><status>Open</status><assignee>dev.one</assignee><subtasks></subtasks></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-100/BRIEFING.md": "# Briefing (fixture stub)\n",
  "/fixture/tickets/acme-invoices/ABC-100/WORK.md": "# ABC-100 — INV-7: `InvoiceIssued` Reports the Revision It Reflects\n\nStory · Medium · dev.one · reporter pm.one · parent ABC-90 · created 2026-08-26\nRepo: `/work/acme-invoices` · branches `feature/ABC-<subtask>`\nJira synced 2026-10-05 11:50. Subtasks are title-only, so the story ACs are the contract.\n\n**Goal:** `InvoiceIssued` carries `revision`, read from `invoices.revision`, on first issue and on correction.\n\n| Subtask | Title | Assignee | Where |\n|---|---|---|---|\n| ABC-101 | Schema dry-run and optional revision in InvoiceIssued | dev.one | platform repo, via `CHANNEL-INVOICES-PLATFORM.md` |\n| ABC-102 | Publish revision from invoices.revision | dev.one | invoices |\n| ABC-103 | Tests: revision reporting and non-ordering | dev.one | invoices |\n\nContracts: platform `schemas/invoice/issued/InvoiceIssued.json` (main `24d4cf8f`: no field yet).\n\nCheck: AC 1 waits on 200 from\n  - https://registry.example/schemas/invoice/issued/0.1.60\n  - https://registry.example/schemas/invoice/issued/0.1.60/revision\n\n## Blocker: none for the code\n\n- `InvoiceIssued.json` accepts extra properties, so ABC-102 builds and publishes before the schema release.\n- Only the schema-file test in ABC-103 (AC 1) needs the new schema release.\n\n## Stack\n\nABC-95 is open and changes the same code:\n`main` ← #149 `feature/ABC-98` (`c49c5d77`) ← #150 `feature/ABC-99` (`40cba4da`) ← `feature/ABC-102` ← `feature/ABC-103`.\n\n## Build order\n\n1. **ABC-101** first: channel out now, because the release gates the AC 1 test.\n2. **ABC-102**: the field on the event, filled from the row on both paths. No code blocker.\n3. **ABC-103** last: tests on the ACs; bumps `schemas` to the release for the schema test.\n\n## Done\n\n- [x] Ticket + 3 subtasks synced 2026-10-05.\n- [x] Architecture checked at `455837e`: registry and data model agree with the ticket.\n- [x] Survey on `feature/ABC-99` @ `40cba4da` (table below).\n\n### Already in the repo, do not rebuild\n\n| What | Where | Built by |\n|---|---|---|\n| `invoices.revision` column | `InvoiceEntity.revision` | ABC-80 |\n| a correction writes it | `InvoiceRepositoryAdapter.correct` | ABC-81 |\n\n## In progress\n\n- **ABC-101**: platform **PR #353** (`4be82f84`), all checks green, dry-run passed. Not merged; release\n  `0.1.60` on merge.\n- **ABC-102**: code done on `feature/ABC-102` (from `feature/ABC-99` @ `40cba4da`).\n  - module tests green: domain 166, application 268\n  - full reactor run green: 1014 tests, checkstyle clean\n  - **PR #152** → `feature/ABC-99`, commit `637f1c83`. CI test run started by hand: run 402668.\n\n## Todo\n\n### ABC-101 (platform, delegated)\n- [ ] platform PR: optional `revision` (integer, minimum 0) on `InvoiceIssued.json` + CHANGELOG entry\n- [ ] its CI dry-run passes; if not, the story is re-scoped\n- [ ] record the released version here\n\n### ABC-102 (invoices), branch `feature/ABC-102` from `feature/ABC-99`\n- [x] `InvoiceIssuedEvent.revision` (`int`, last component)\n- [x] `IssuedInvoice.revision`, `CorrectedInvoice.revision`, filled by the mapper from the row\n- [x] both builders read it from the returned invoice, not from the command (AC 4)\n- [x] callers and existing tests compile; new `IssuedInvoiceTest`, `CorrectedInvoiceTest` for the guards\n- [ ] full reactor green → code-style pass on every staged file → stage, hand over (PR text `PR-ABC-102.md`)\n\n### ABC-103 (invoices), branch `feature/ABC-103` from `feature/ABC-102`\n\n**Drafted: `draft-ABC-103/ABC-103.patch`** (+ README), applies on staged ABC-102.\n- full build green (worktree, 102 + 103): 1023 tests; schema test 5/5, IT 21/21\n- push only after #353 merges (`0.1.60` not released before that)\n\n- [ ] AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0\n- [ ] AC 3: correction at 1 → republished with 1\n- [ ] AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never\n      disagree with the row)\n- [ ] AC 5: `ce_sequence` = invoice version, never the revision\n- [ ] AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates\n- [ ] AC 6: `InvoiceVoided` schema declares no `revision`\n- [ ] bump `schemas.version` 0.1.58 → 0.1.60 once released\n- [ ] IT helper: use the revision constants; the payload check asserts `isInt()` first\n\n## Decisions\n\n- Field type on the record: `int` (always set on both paths). Schema stays optional.\n\n## Ignored / not ours\n\n- Widening `InvoiceIssued.result`: another story.\n",
  "/fixture/tickets/acme-invoices/ABC-120/WORK.md": "# ABC-120 — Archive invoices older than seven years\n\nTask · Low · dev.one\n",
  "/fixture/tickets/acme-invoices/ABC-130/ABC-130.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-130] Totals round the wrong way</title><key>ABC-130</key><summary>Totals round the wrong way</summary><type>Bug</type><status>Closed</status><assignee>dev.one</assignee></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-140/ABC-140.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-140] INV-9: Refund Notes Carry Their Reason</title><key>ABC-140</key><summary>INV-9: Refund Notes Carry Their Reason</summary><type>Story</type><status>To Do</status><assignee>dev.one</assignee></item></channel></rss>",
  "/fixture/tickets/acme-invoices/ABC-90/ABC-110/ABC-110.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-110] INV-8: Credit Notes Name the Invoice They Correct</title><key>ABC-110</key><summary>INV-8: Credit Notes Name the Invoice They Correct</summary><type>Story</type><parent>ABC-90</parent><status>Blocked</status><assignee>dev.one</assignee><subtasks><subtask id=\"1\">ABC-111</subtask><subtask id=\"2\">ABC-112</subtask></subtasks></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-90/ABC-110/ABC-111.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-111] Credit note reference</title><key>ABC-111</key><summary>Credit note reference</summary><type>Sub-task</type><parent>ABC-110</parent><status>In Progress</status><assignee>dev.one</assignee></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/ABC-90/ABC-90.xml": "<rss version=\"0.92\"><channel><item><title>[ABC-90] Invoice corrections</title><key>ABC-90</key><summary>Invoice corrections</summary><type>Epic</type><status>In Progress</status><assignee>pm.one</assignee></item></channel></rss>\n",
  "/fixture/tickets/acme-invoices/no-ticket/PR-12/NOTES.md": "Notes for a PR with no ticket.\n",
  "/fixture/sessions/101.json": "{\"pid\": 101, \"sessionId\": \"s-own\", \"cwd\": \"/work/acme-invoices\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"ABC-100\", \"status\": \"busy\", \"statusUpdatedAt\": 999000, \"messagingSocketPath\": \"/tmp/s/101.sock\", \"startedAt\": 200}\n",
  "/fixture/sessions/102.json": "{\"pid\": 102, \"sessionId\": \"s-platform\", \"cwd\": \"/work/acme-platform\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"platform-chat\", \"status\": \"idle\", \"statusUpdatedAt\": 700000, \"messagingSocketPath\": \"/tmp/s/102.sock\"}\n",
  "/fixture/sessions/103.json": "{\"pid\": 103, \"sessionId\": \"s-tools\", \"cwd\": \"/work/tools\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"tools\", \"status\": \"busy\", \"statusUpdatedAt\": 990000, \"messagingSocketPath\": \"/tmp/s/103.sock\", \"startedAt\": 200}\n",
  "/fixture/sessions/104.json": "{\"pid\": 104, \"sessionId\": \"s-review\", \"cwd\": \"/work/acme-invoices\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"review acme-invoices #152\", \"status\": \"idle\", \"statusUpdatedAt\": 900000}\n",
  "/fixture/sessions/105.json": "{\"pid\": 105, \"sessionId\": \"s-headless\", \"cwd\": \"/work/acme-invoices\", \"kind\": \"interactive\", \"entrypoint\": \"sdk-cli\", \"name\": \"runner\", \"status\": \"busy\", \"statusUpdatedAt\": 900000}\n",
  "/fixture/sessions/106.json": "{\"pid\": 106, \"sessionId\": \"s-gone\", \"cwd\": \"/work/acme-invoices\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"gone\", \"status\": \"idle\", \"statusUpdatedAt\": 100000}\n",
  "/fixture/sessions/107.json": "{\"pid\": 107, \"sessionId\": \"s-own\", \"cwd\": \"/work/acme-invoices\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"ABC-100\", \"status\": \"idle\", \"statusUpdatedAt\": 500000, \"startedAt\": 100}\n",
  "/fixture/sessions/108.json": "{\"pid\": 108, \"sessionId\": \"s-tools\", \"cwd\": \"/work/tools\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"tools-old\", \"status\": \"idle\", \"statusUpdatedAt\": 400000, \"startedAt\": 50}\n",
  "/fixture/sessions/109.json": "{\"pid\": 109, \"sessionId\": \"s-tests\", \"cwd\": \"/work/acme-invoices-ABC-103\", \"kind\": \"interactive\", \"entrypoint\": \"cli\", \"name\": \"ABC-103 tests\", \"status\": \"busy\", \"statusUpdatedAt\": 995000, \"startedAt\": 300}\n"
 },
 "facts": {
  "repo": "acme-invoices",
  "siblings": [
   "acme-invoices",
   "acme-platform"
  ],
  "head": "feature/ABC-102",
  "local": [
   "feature/ABC-102",
   "feature/ABC-99",
   "feature/ABC-98",
   "feature/ABC-111",
   "main"
  ],
  "refs": {
   "acme-invoices": [
    "feature/ABC-102",
    "feature/ABC-99",
    "feature/ABC-98",
    "main"
   ],
   "acme-platform": [
    "feature/ABC-101",
    "main"
   ]
  },
  "prs": {
   "feature/ABC-101": {
    "number": 353,
    "state": "OPEN",
    "baseRefName": "main",
    "headRefOid": "4be82f84",
    "title": "[ABC-101] Add optional revision to InvoiceIssued",
    "url": "https://github.example/acme/acme-platform/pull/353"
   },
   "feature/ABC-102": {
    "number": 152,
    "state": "OPEN",
    "baseRefName": "feature/ABC-99",
    "headRefOid": "637f1c83",
    "title": "[ABC-102] Publish revision from invoices.revision",
    "url": "https://github.example/acme/acme-invoices/pull/152"
   },
   "feature/ABC-99": {
    "number": 150,
    "state": "OPEN",
    "baseRefName": "feature/ABC-98",
    "headRefOid": "40cba4da",
    "title": "[ABC-99] Correct an issued invoice",
    "url": "https://github.example/acme/acme-invoices/pull/150"
   },
   "feature/ABC-98": {
    "number": 149,
    "state": "OPEN",
    "baseRefName": "main",
    "headRefOid": "c49c5d77",
    "title": "[ABC-98] Corrected invoice",
    "url": "https://github.example/acme/acme-invoices/pull/149"
   }
  },
  "checks": {
   "152": [
    {
     "name": "labeler",
     "bucket": "pass"
    },
    {
     "name": "scan",
     "bucket": "fail"
    },
    {
     "name": "stale-main",
     "bucket": "pass",
     "required": true
    }
   ],
   "353": [
    {
     "name": "build",
     "bucket": "pass",
     "required": true
    },
    {
     "name": "validate-schemas",
     "bucket": "pass",
     "required": true
    },
    {
     "name": "Code Quality",
     "bucket": "pass"
    }
   ]
  },
  "runs": {
   "feature/ABC-102": [
    {
     "databaseId": 402668,
     "status": "in_progress",
     "conclusion": "",
     "workflowName": "ci-deploy",
     "headSha": "637f1c83",
     "event": "workflow_dispatch"
    }
   ]
  },
  "reviews": {
   "353": {
    "decision": "APPROVED",
    "approvals": 1
   }
  },
  "sessions_dir": "sessions",
  "own_pid": 101,
  "alive": [
   101,
   102,
   103,
   104,
   105,
   107,
   108,
   109
  ],
  "now_ms": 1000000,
  "git": {
   "/work/acme-platform": [
    "acme-platform",
    "feature/ABC-101"
   ],
   "/work/tools": [
    "tools",
    "main"
   ],
   "/work/acme-invoices": [
    "acme-invoices",
    "feature/ABC-102"
   ],
   "/work/acme-invoices-ABC-103": [
    "acme-invoices",
    "feature/ABC-103"
   ]
  },
  "jira": {
   "issues": {
    "ABC-100": {
     "key": "ABC-100",
     "summary": "InvoiceIssued Reports the Revision It Reflects",
     "type": "Story",
     "status": "In Progress",
     "assignee": "dev.one",
     "updated": "2026-10-06T08:00:00+0000",
     "links": [
      "ABC-200"
     ],
     "how": {
      "ABC-200": "relates to"
     }
    },
    "ABC-101": {
     "key": "ABC-101",
     "summary": "Schema dry-run",
     "type": "Sub-task",
     "status": "Done",
     "assignee": "dev.one",
     "updated": "2026-10-05T12:00:00+0000",
     "links": []
    },
    "ABC-102": {
     "key": "ABC-102",
     "summary": "Publish revision",
     "type": "Sub-task",
     "status": "In Review",
     "assignee": "dev.one",
     "updated": "2026-10-06T09:05:00+0000",
     "links": []
    },
    "ABC-103": {
     "key": "ABC-103",
     "summary": "Tests",
     "type": "Sub-task",
     "status": "Open",
     "assignee": "you",
     "updated": "2026-10-06T10:20:00+0000",
     "links": []
    },
    "ABC-200": {
     "key": "ABC-200",
     "summary": "Consumer of the revision",
     "type": "Task",
     "status": "In QA",
     "assignee": "qa.one",
     "updated": "2026-10-06T09:30:00+0000",
     "links": [
      "ABC-100"
     ]
    }
   },
   "events": {
    "ABC-102": [
     {
      "at": "2026-10-06T09:00:00+0000",
      "who": "rev.one",
      "kind": "change",
      "field": "status",
      "from": "In Progress",
      "to": "In Review",
      "url": "https://jira.example/browse/ABC-102"
     },
     {
      "at": "2026-10-06T09:05:00+0000",
      "who": "qa.one",
      "kind": "comment",
      "what": "QA passed on dev",
      "url": "https://jira.example/browse/ABC-102?focusedCommentId=1"
     }
    ],
    "ABC-200": [
     {
      "at": "2026-10-06T09:30:00+0000",
      "who": "pm.one",
      "kind": "change",
      "field": "assignee",
      "from": "dev.two",
      "to": "qa.one",
      "url": "https://jira.example/browse/ABC-200"
     }
    ],
    "ABC-103": [
     {
      "at": "2026-10-06T10:00:00+0000",
      "who": "pm.one",
      "kind": "change",
      "field": "status",
      "from": "Closed",
      "to": "Reopened",
      "url": "https://jira.example/browse/ABC-103"
     },
     {
      "at": "2026-10-06T10:00:00+0000",
      "who": "pm.one",
      "kind": "change",
      "field": "status",
      "from": "Reopened",
      "to": "In Progress",
      "url": "https://jira.example/browse/ABC-103"
     },
     {
      "at": "2026-10-06T10:01:00+0000",
      "who": "pm.one",
      "kind": "change",
      "field": "status",
      "from": "In Progress",
      "to": "Open",
      "url": "https://jira.example/browse/ABC-103"
     },
     {
      "at": "2026-10-06T10:10:00+0000",
      "who": "you",
      "kind": "comment",
      "what": "Picking this up",
      "url": "https://jira.example/browse/ABC-103?focusedCommentId=7"
     },
     {
      "at": "2026-10-06T10:15:00+0000",
      "who": "you",
      "kind": "change",
      "field": "status",
      "from": "Open",
      "to": "In Progress",
      "url": "https://jira.example/browse/ABC-103"
     },
     {
      "at": "2026-10-06T10:20:00+0000",
      "who": "pm.one",
      "kind": "change",
      "field": "assignee",
      "from": "dev.two",
      "to": "you",
      "url": "https://jira.example/browse/ABC-103"
     }
    ]
   }
  },
  "key_prs": {
   "ABC-200": [
    {
     "number": 41,
     "url": "https://github.example/acme/acme-ledger/pull/41",
     "title": "[ABC-200] Read the revision from InvoiceIssued",
     "state": "MERGED",
     "headRefName": "feature/ABC-200",
     "baseRefName": "main",
     "mergedAt": "2026-10-06T09:20:00Z"
    },
    {
     "number": 44,
     "url": "https://github.example/acme/acme-ledger/pull/44",
     "title": "Show the revision on the ledger page",
     "state": "OPEN",
     "headRefName": "feature/ABC-200-page",
     "baseRefName": "main",
     "mergedAt": ""
    },
    {
     "number": 150,
     "url": "https://github.example/acme/acme-invoices/pull/150",
     "title": "[ABC-99] Revision column",
     "state": "OPEN",
     "headRefName": "feature/ABC-99",
     "baseRefName": "main",
     "mergedAt": ""
    }
   ]
  },
  "push_runs": {
   "github.example/acme/acme-ledger": [
    {
     "databaseId": 902,
     "status": "completed",
     "conclusion": "success",
     "workflowName": "Code Quality",
     "headSha": "c2",
     "createdAt": "2026-10-06T09:20:30Z",
     "url": "https://github.example/acme/acme-ledger/actions/runs/902"
    },
    {
     "databaseId": 901,
     "status": "completed",
     "conclusion": "success",
     "workflowName": "CI / Deploy",
     "headSha": "c2",
     "createdAt": "2026-10-06T09:20:30Z",
     "url": "https://github.example/acme/acme-ledger/actions/runs/901"
    },
    {
     "databaseId": 880,
     "status": "completed",
     "conclusion": "failure",
     "workflowName": "CI / Deploy",
     "headSha": "c1",
     "createdAt": "2026-10-05T16:00:00Z",
     "url": "https://github.example/acme/acme-ledger/actions/runs/880"
    }
   ]
  },
  "http_codes": {
   "https://registry.example/schemas/invoice/issued/0.1.60": "404",
   "https://registry.example/schemas/invoice/issued/0.1.60/revision": "200"
  }
 }
}
