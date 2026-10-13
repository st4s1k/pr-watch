# ABC-100 — INV-7: `InvoiceIssued` Reports the Revision It Reflects

Story · Medium · dev.one · reporter pm.one · parent ABC-90 · created 2026-08-26
Repo: `/work/acme-invoices` · branches `feature/ABC-<subtask>`
Jira synced 2026-10-05 11:50. Subtasks are title-only, so the story ACs are the contract.

**Goal:** `InvoiceIssued` carries `revision`, read from `invoices.revision`, on first issue and on correction.

| Subtask | Title | Assignee | Where |
|---|---|---|---|
| ABC-101 | Schema dry-run and optional revision in InvoiceIssued | dev.one | platform repo, via `CHANNEL-INVOICES-PLATFORM.md` |
| ABC-102 | Publish revision from invoices.revision | dev.one | invoices |
| ABC-103 | Tests: revision reporting and non-ordering | dev.one | invoices |

Contracts: platform `schemas/invoice/issued/InvoiceIssued.json` (main `24d4cf8f`: no field yet).

Check: AC 1 waits on 200 from
  - https://registry.example/schemas/invoice/issued/0.1.60
  - https://registry.example/schemas/invoice/issued/0.1.60/revision

## Blocker: none for the code

- `InvoiceIssued.json` accepts extra properties, so ABC-102 builds and publishes before the schema release.
- Only the schema-file test in ABC-103 (AC 1) needs the new schema release.

## Stack

ABC-95 is open and changes the same code:
`main` ← #149 `feature/ABC-98` (`c49c5d77`) ← #150 `feature/ABC-99` (`40cba4da`) ← `feature/ABC-102` ← `feature/ABC-103`.

## Build order

1. **ABC-101** first: channel out now, because the release gates the AC 1 test.
2. **ABC-102**: the field on the event, filled from the row on both paths. No code blocker.
3. **ABC-103** last: tests on the ACs; bumps `schemas` to the release for the schema test.

## Done

- [x] Ticket + 3 subtasks synced 2026-10-05.
- [x] Architecture checked at `455837e`: registry and data model agree with the ticket.
- [x] Survey on `feature/ABC-99` @ `40cba4da` (table below).

### Already in the repo, do not rebuild

| What | Where | Built by |
|---|---|---|
| `invoices.revision` column | `InvoiceEntity.revision` | ABC-80 |
| a correction writes it | `InvoiceRepositoryAdapter.correct` | ABC-81 |

## In progress

- **ABC-101**: platform **PR #353** (`4be82f84`), all checks green, dry-run passed. Not merged; release
  `0.1.60` on merge.
- **ABC-102**: code done on `feature/ABC-102` (from `feature/ABC-99` @ `40cba4da`).
  - module tests green: domain 166, application 268
  - full reactor run green: 1014 tests, checkstyle clean
  - **PR #152** → `feature/ABC-99`, commit `637f1c83`. CI test run started by hand: run 402668.

## Todo

### ABC-101 (platform, delegated)
- [ ] platform PR: optional `revision` (integer, minimum 0) on `InvoiceIssued.json` + CHANGELOG entry
- [ ] its CI dry-run passes; if not, the story is re-scoped
- [ ] record the released version here

### ABC-102 (invoices), branch `feature/ABC-102` from `feature/ABC-99`
- [x] `InvoiceIssuedEvent.revision` (`int`, last component)
- [x] `IssuedInvoice.revision`, `CorrectedInvoice.revision`, filled by the mapper from the row
- [x] both builders read it from the returned invoice, not from the command (AC 4)
- [x] callers and existing tests compile; new `IssuedInvoiceTest`, `CorrectedInvoiceTest` for the guards
- [ ] full reactor green → code-style pass on every staged file → stage, hand over (PR text `PR-ABC-102.md`)

### ABC-103 (invoices), branch `feature/ABC-103` from `feature/ABC-102`

**Drafted: `draft-ABC-103/ABC-103.patch`** (+ README), applies on staged ABC-102.
- full build green (worktree, 102 + 103): 1023 tests; schema test 5/5, IT 21/21
- push only after #353 merges (`0.1.60` not released before that)

- [ ] AC 2: first issue → `InvoiceIssued.revision` 0, `invoices.revision` 0
- [ ] AC 3: correction at 1 → republished with 1
- [ ] AC 4: redelivered event → nothing published (a replay publishes nothing, so the field can never
      disagree with the row)
- [ ] AC 5: `ce_sequence` = invoice version, never the revision
- [ ] AC 1 (needs release): `InvoiceIssued` schema declares optional integer; a payload without it validates
- [ ] AC 6: `InvoiceVoided` schema declares no `revision`
- [ ] bump `schemas.version` 0.1.58 → 0.1.60 once released
- [ ] IT helper: use the revision constants; the payload check asserts `isInt()` first

## Decisions

- Field type on the record: `int` (always set on both paths). Schema stays optional.

## Ignored / not ours

- Widening `InvoiceIssued.result`: another story.
