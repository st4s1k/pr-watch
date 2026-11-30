---
name: a-part-of-an-item-builds-and-reviews-at-its-own
date: 2026-12-01
section: how-we-build
state: in force
---

# A part of an item built in parts is built and reviewed at its own size

The plan stays at the item's size. Each part is built and reviewed by the models of its own size, and an S part has no
review, as an S item has none. The plan session writes each part's size in its heading,
`## Part <N> (<S|M|L|XL>): <title>`. A part with no size takes the item's. An item with one part keeps the item's size,
so a one-part XL still gets Fable. The review log line `review: <size>, ...` and the devboard's parts table show the
part's size.
Why: the maintainer, 2026-12-01, "there is a possiblity of an xl item without multiple parts, so we can keep fable for
XL, but parts should use models appropriate to individual part size". The night before, part 12 of an XL Refactor item
ran two Fable high reviews, the second 1.46 M units for 0 finds.
