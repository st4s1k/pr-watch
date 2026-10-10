# Settings → Tickets

What happens to your Jira tickets by itself. Back to [Configuration](../README.md) or the [README](../../../README.md).
The switches themselves sit in the flow at the top of the **My tickets** tab: **Plan**, **Build** and **Ready**
([The dashboard → My tickets](../../using/README.md)).

Open it with ⚙, or the link `#settings/tickets`.

![Settings, Tickets](settings-tickets.png)

### Build by itself up to (points)

**Build**, the second switch of My tickets' flow, builds a ready plan without your **Build it**, but only for a
ticket of up to this many story points. A ticket with no points never builds by itself: it waits for you. The switch
itself is `tickets.auto_build`, off by default.

Key `tickets.build_max_points`, default `3`. Rule: a whole number of 0 or more.

### Sessions at once

How many of PR Watch's sessions on your tickets may plan or build at the same time, 1 to 4. A session counts from its
start until its draft PR. The tickets **Plan** starts next wait their turn: their line says *"Queued · 1st"*. Each
session uses your Claude plan.

Key `tickets.at_once`, default `1`. Rule: a whole number from 1 to 4.
