# Tools queue: hard groom, proposal (2026-10-23)

Applied 2026-10-23 (the maintainer: "approve the groom"), through dev/inbox/tools/. One change at apply: the 4
TypeScript items were dropped too; the whole dev-side port is done in one go outside the queue, and takes "Placed:
last" and "a pin with quotes". The docs-sweep skip went into "Page tests not queued". 5 items left.

Proposal only. Nothing changes until the maintainer says yes.

Read from origin/main dev/work.md (50 items) and dev/inbox/tools/ (5 adds, 17 removals not yet applied). The 17
removals are already decided and not listed again: 15 TypeScript ports, the old copy of parts 3-4, and "each check
and fix as its own row". That leaves 38 items: 9 keep, 6 merge, 23 drop.

## Keep (9)

- A doctor's fix for a failed release ships before the release is cut again — in flight: check passed, waits for its push.
- Releases are cut a few times a day, not per item — fewer picture and tests-job runs; the biggest saving.
- Items are short and tests go where a break would hurt — cheaper builds; prompt lines only.
- The tests job never queues a bug for a page test, and no build writes one — stops page-test bugs filling the tests queue.
- TypeScript: no new Python lands in dev/ (the ratchet, the boy-scout port) — keep the ratchet and prompt lines; cut the groom pre-check.
- TypeScript: groom.py goes; the queue's order is one TypeScript module — the order lives twice today; every change pays twice.
- TypeScript: queuedir.py and queue-migrate.py go — port queuedir only; delete queue-migrate after its one run.
- TypeScript: queue-add.py and tools-work.py go — queue code, ported now by the pet-project rule.
- A restart starts its wait again; the tests runner is never held by load — already built on a branch; frees the tests runner.

## Merge (6)

- A failed release whose version has since been released starts no doctor — into "Releases a few a day": same watchdog release code.
- A build puts new PR Watch code in its plugin, never raises the counts — into "Items are short": prompt lines, same prompts.
- The groom asks to rewrite a queued app item that extends a loose file — into "Items are short": one groom prompt line.
- A test_architecture failure queues a bug that moves or splits the code — into "Page tests not queued": same bugitems.ts queueBugs.
- An item the maintainer sends to the bottom is "Placed: last" — into the groom.py port: same order code, built once.
- A pin can name an item whose title has quotes in it — into the groom.py port: same order code, built once.

## Drop (23)

- A build that changes a screen runs ux-check's States and Words steps — maintainer checks screens by eye; +5-10 % per screen build.
- The queue is a folder of item files, parts 3 and 4 (app lanes, no inbox) — XL; batched releases make the clash rare; lanes stay lists.
- ship.py takes "No visible change" like "Nothing visible yet" — builds pass by rewording; a fix forces a Python port.
- A build that changed nothing to ship says "nothing to release" on its card — rare board wording; batching changes release times anyway.
- The flow watch expects a ticket's next step only at its last PR's merge — M, touches the app, for false alarms; mute "missed" instead.
- Every cut line on the dev board shows its whole text on hover — board looks; an M for a hover.
- The Usage card shows who used what in one table — L board feature; not delivery.
- An In flight card sees its runner's plan session — board display, not delivery.
- The personal copy's release copy goes past a failed release — personal mirror; never blocks a release; next run catches up.
- A queued item that already shipped is dropped by a plain check — rare; the build drops a shipped item itself.
- On a calm week the Usage card is a folded card — board looks.
- A build that changes the page takes the README pictures before it ships — pictures per build undo batched releases.
- The usage report counts a session's workflows and agents under it — nice-to-have; touching usage.py forces its port.
- When sessions fail on login, the runners wait and start again by themselves — seen once; a hand restart costs less than an M.
- A day on the week chart lights up on hover; a click opens the Day view — board feature; nice-to-have.
- NOW's Pause and Session sit right after each runner's % — board polish.
- The board's SETTINGS card draws each runner in its own thin box — board polish.
- The dev board groups its cards under one heading per lane — M board polish.
- "Builds may use" has five choices, not eight — M, touches the Python gate; nice-to-have.
- Docs sweep: dev/specs/devboard.md — dev-only spec drift; maintenance-mode work.
- Move-out: the dev board's register.tsx split by concern — file-size tidying; maintenance-mode work.
- The queue row under the pointer sits on a faint band — board polish.
- The In flight card's check row says what runs now: Check, Fix, Check #2 — board label, not delivery.

## Two small asks that come with it

- A failed README picture should not stop a release: the pictures are docs now. One line in "Releases a few a day".
- The daily docs sweep should skip dev/ pages, or it queues the dropped devboard.md item again tomorrow.

If dev/queue/tools/ is live when this is applied, a drop is a file delete.
