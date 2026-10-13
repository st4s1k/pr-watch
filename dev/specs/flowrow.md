# My PRs' flow stays one row down to 300 px

The maintainer, 2026-10-09, on a 546 px window where the flow stood one switch per row: "I think this doesn't need to
be vertical so soon anymore", then "yes queue it" to the mockup specs/flowrow-accepted.png (mockups/flowrow).

## Why
`ui/mineflow/mineflow.css` stacks the flow below 560 px (`@container (max-width: 560px)`), a width set before the flow
became one row of slim switches with short names (Review, Fix, Push, Merge). The row needs about 300 px: four columns
of at least 70 px, the line between two switches still visible.

## Expected
- The container query becomes `@container (max-width: 299px)`: 300 px and wider, one row (546 px, 420, 375, 320 in the
  mockup); below, one switch per row as today.
- The header comment and mineflow.js's comment say 300 px; the gallery's narrow frame shows the row.
- Nothing else changes.

## Tests
- tests/test_pages.py: the flow is one row at 320 px and 546 px, one per row at 290 px.
