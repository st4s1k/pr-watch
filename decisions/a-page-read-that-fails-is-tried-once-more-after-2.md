---
name: a-page-read-that-fails-is-tried-once-more-after-2
date: 2026-12-21
section: product
state: in force
---

# A page read that fails is tried once more after 2 seconds; a second failure in a row shows one line in Errors until a read works again (2026-12-21).

Dev chat pick while the maintainer was away, 2026-12-21.

Sometimes PR Watch cannot read its page from its database. The database does not open, one table's read fails, or the read itself crashes. Then PR Watch reads once more 2 s later. When that read fails too, one record goes into Errors. The next read that works clears it. Meanwhile the window keeps the last good page.

Why: before, a failed read was dropped without a word, and the change counted as read. The page stopped changing until the next database change or press, and nothing said so.

How: the 2 s try reads the app's own database, not GitHub or Jira. So "The check's interval is the only timer for remote state." does not cover it. "A page that cannot start says so, and the dashboard always runs the code on disk." has the same shape. That page reads every 2 s, and it puts one record in Errors.

The limit: when the database itself cannot be opened, no Errors record can be written, because Errors lives in that same database. Then only the actions log says why.

Downside: one more timer in the page reader, and one Errors line for each outage. The worst case, no database at all, still shows nothing in the window.
