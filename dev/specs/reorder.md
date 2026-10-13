# Drag the review queue into any order

The maintainer (2026-10-01): "I want to be able to drag items in the review line and reorder them as I wish".
Today the order is computed (bin/background.py): Review now / Go first first, then a PR waiting longer than
max_wait, then smallest first; private reviews after every pass on others' PRs. Go first only moves one to the front.

Build:
- The Review queue panel (dashboard side column, and the menu-bar panel's "queued" list): each queued row has a drag
  handle (⋮⋮, shown on hover; the whole row drags on touch); dropping shows a line where it lands. The running pass is
  not draggable and stays first.
- Keyboard and phone: each queued row also has Move up / Move down (in its hover actions / a long press menu), so
  nothing needs a mouse.
- A drop saves your order (POST "queue-order" with the PR keys in order; the server's answer carries the new state,
  as every control does). Your order wins over the computed one for the PRs you placed: the next pass is the first of
  your order. A PR that comes in later goes in by today's rules after the ones you placed (Review now / Go first still
  go to the very front). A PR that leaves (merged, reviewed, closed) drops out; the rest keep your order.
- "Reset to automatic order" link under the queue when you have placed any (back to the computed order).
- Cards show the place from your order ("Queued · 2nd"); the actions log says "queue reordered by you: api #12,
  web #7, ..." once per drop.
- With item "Reviews at once" (two queues), each queue keeps its own order; a PR cannot be dragged into the other queue.
- Tests: a drop changes which pass starts next; a new PR goes after the placed ones; Go first still goes first; Reset
  restores the computed order; Move up/down by keyboard; the running row cannot move; phone width.
