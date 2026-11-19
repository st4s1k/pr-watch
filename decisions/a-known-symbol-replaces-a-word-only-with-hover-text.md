---
name: a-known-symbol-replaces-a-word-only-with-hover-text
date: 2026-11-19
section: product
state: in force
---

# A known symbol replaces a button's word only with a hover text and an aria-label; the ticket's Expand is a maximize-2 icon in the head's top-right corner.

A press whose meaning has a common symbol may drop its word. It then shows the icon alone, with no box. It gets a wash
on hover, the app's own tooltip (data-pop) as its hover text, and an aria-label with the same words. A menu row keeps
its word. The first one is the My tickets side column's Expand. It is Lucide maximize-2, last in the column's head
after Stages, with the hover text "Expand ticket". A 320 px column wraps the head, the key on its own line.
Why: the maintainer asked for an icon in place of the Expand word box on 2026-11-17 16:03. At 16:20 they liked the
icon but not its place. On 2026-11-19 02:03 they picked the top-right corner and the wrap at 320 px from
placement.png. The page had no rule for an icon-only button before. Built by the item
`item-the-my-tickets-side-columns`.
