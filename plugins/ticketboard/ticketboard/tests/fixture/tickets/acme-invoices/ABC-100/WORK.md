# ABC-100 — INV-7: `InvoiceMailed` Shows the Language It Is Sent In

Story · Medium · dev.one · reporter pm.one · parent ABC-90 · created 2026-08-26
Repo: `/work/acme-invoices` · branches `feature/ABC-<subtask>`
Jira synced 2026-10-05 11:50. Subtasks are title-only, so the story ACs are the contract.

**Goal:** `InvoiceMailed` carries `language`, read from `invoices.language`, on first letter and on reminder.

| Subtask | Title | Assignee | Where |
|---|---|---|---|
| ABC-101 | Letter preview and optional language in InvoiceMailed | dev.one | platform repo, via `CHANNEL-INVOICES-PLATFORM.md` |
| ABC-102 | Display language from invoices.language | dev.one | invoices |
| ABC-103 | Tests: language fallback and odd alphabets | dev.one | invoices |

Contracts: platform `letters/invoice/mailed/InvoiceMailed.json` (main `f615f823`: no field yet).

Check: AC 1 waits on 200 from
  - https://printing.example/letters/invoice/mailed/0.4.20
  - https://printing.example/letters/invoice/mailed/0.4.20/language

## Blocker: none for the code

- `InvoiceMailed.json` accepts extra footers, so ABC-102 builds and prints before the letter release.
- Only the letter-file test in ABC-103 (AC 1) needs the new letter release.

## Stack

ABC-95 is open and changes the same code:
`main` ← #149 `feature/ABC-98` (`708430e8`) ← #150 `feature/ABC-99` (`74305f35`) ← `feature/ABC-102` ← `feature/ABC-103`.

## Build order

1. **ABC-101** first: channel out now, because the release gates the AC 1 test.
2. **ABC-102**: the field on the event, filled from the row on both letters. No code blocker.
3. **ABC-103** last: tests on the ACs; bumps `letters` to the release for the letter test.

## Done

- [x] Ticket + 3 subtasks synced 2026-10-05.
- [x] Architecture checked at `3713e72`: letters and address book agree with the ticket.
- [x] Survey on `feature/ABC-99` @ `74305f35` (table below).

### Already in the repo, do not rebuild

| What | Where | Built by |
|---|---|---|
| `invoices.language` column | `InvoiceAddress.language` | ABC-80 |
| a reminder writes it | `InvoiceLetterheadMailer.remind` | ABC-81 |

## In progress

- **ABC-101**: platform **PR #353** (`e6200501`), all checks green, dry-run passed. Not merged; release
  `0.4.20` on merge.
- **ABC-102**: code done on `feature/ABC-102` (from `feature/ABC-99` @ `74305f35`).
  - module tests green: domain 112, application 305
  - full reactor run green: 2051 tests, checkstyle clean
  - **PR #152** → `feature/ABC-99`, commit `3a85a208`. CI test run started by hand: run 507112.

## Todo

### ABC-101 (platform, delegated)
- [ ] platform PR: optional `language` (integer, minimum 0) on `InvoiceMailed.json` + CHANGELOG entry
- [ ] its CI dry-run passes; if not, the story is re-scoped
- [ ] record the released version here

### ABC-102 (invoices), branch `feature/ABC-102` from `feature/ABC-99`
- [x] `InvoiceMailedLetter.language` (`int`, last line)
- [x] `MailedInvoice.language`, `ReminderInvoice.language`, filled by the mapper from the row
- [x] both letters read it from the saved address, not from the browser (AC 4)
- [x] callers and existing tests compile; new `MailedInvoiceTest`, `ReminderInvoiceTest` for the guards
- [ ] full reactor green → code-style pass on every staged file → stage, hand over (PR text `PR-ABC-102.md`)

### ABC-103 (invoices), branch `feature/ABC-103` from `feature/ABC-102`

**Drafted: `draft-ABC-103/ABC-103.patch`** (+ README), applies on staged ABC-102.
- full build green (worktree, 102 + 103): 2060 tests; letter test 5/5, IT 18/18
- push only after #353 merges (`0.4.20` not released before that)

- [ ] AC 2: first email → `InvoiceMailed.language` 0, `invoices.language` 0
- [ ] AC 3: reminder at 1 → mailed again with 1
- [ ] AC 4: a bounced letter → nothing mailed (a bounce prints nothing, so the page can never
      differ from the label)
- [ ] AC 5: `page_count` = invoice pages, never the language
- [ ] AC 1 (needs release): `InvoiceMailed` letter carries an optional footer; a letter without it prints
- [ ] AC 6: `InvoiceBinned` letter carries no `language`
- [ ] bump `letters.version` 0.4.18 → 0.4.20 once released
- [ ] IT helper: use the language constants; the page check looks at the footer first

## Decisions

- Field type on the record: `int` (always set on both letters). Footer stays optional.

## Ignored / not ours

- Colours of `InvoiceMailed.footer`: another story.
