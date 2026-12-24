---
name: panes-cards-and-prose-use-one-four-role-spacing
date: 2026-12-24
section: product
state: in force
---

# Panes, cards, and prose use one four-role spacing grammar and calm inline text (2026-12-24).

Panes use 12 px outer padding across the window. Cards, bubbles, code blocks, and swatches use 12 by 10 px inner padding inside one flat frame. Never nest a bordered card inside another bordered card.

Vertical rhythm uses three steps. Keep 4 px inside a group, 8 to 10 px between items, and 14 px between sections. Tables built with `TableParts` keep 8 px left space clear of the row accent bar in headers and rows.

Inline code uses a soft tinted fill with no border and 3 px gap between stacked lines. Inline links in chat prose stay plain blue text at rest and underline on hover only. Chat surface footers place the close action as quiet muted text at the right, not as a boxed button. `codeguard` blocks raw `Margin` numbers outside `theme.rs`.

Why. On 2026-12-24, screens drifted between airy panes like Sessions and cramped boxes filled with code borders, permanent underlines, and double frames. The maintainer approved one shared spacing grammar and calm inline styling across the app (`~/.pr-watch-dev/mockups/chat-surface-calm/comparison-dark.png`, `comparison-light.png`).
