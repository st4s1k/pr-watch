---
name: waiting-for-gate-is-a-state-in-the-ticket-and-pr
date: 2026-12-25
section: product
state: in force
---

# Waiting for gate is a state in the ticket and PR state machines (2026-12-25).

When the usage gate blocks starting an automatic session, the ticket or PR enters the `Waiting for gate` state.
This applies across My tickets, My PRs, and PR reviews.
The state stores the next step it will resume, the limit name, and the reopen time.
While in `Waiting for gate`, the stuck-timeout clock pauses and the row shows when the gate reopens.
When the gate opens, the check moves the card straight into its saved next step automatically.
A manual action such as `Start`, `Build it`, `Review now`, or `Fix now` leaves `Waiting for gate` at once.
External events such as `Merged`, `Closed`, `Done`, or `Reassigned` leave `Waiting for gate` cleanly.
Each Stages diagram draws `Waiting for gate` as a dedicated node alongside `Stopped`.

Why: On 2026-12-25, the maintainer chose a dedicated `Waiting for gate` state over a hold flag on the prior state.
Making it a node keeps gate pauses explicit in every state machine and Stages diagram.
