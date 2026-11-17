---
name: shut-down-stops-everything-manual-stops-only-the
date: 2026-10-03
section: product
state: in force
---

# Shut down stops everything; Manual stops only the PR checks.

Shut down takes the watcher out of launchd (disabled,
so it stays off after a login or a restart) until Power on. Meanwhile there are no checks, no reviews, no updates. It
always asks first (with a review running, let it finish, or stop it). The dashboard stays up, so Power on is always
there. The power button is an icon alone. It is red while it runs (a click shuts down). It is green while shut down (a
click powers on, without asking). It is also green when the watcher is not loaded, because Power on loads it. The
control bar reads Check now, the picker, then Power alone at its far right (see "The header holds the status"). An
update or a Settings change keeps it off; Install turns it on. Off by choice is never an error. Why: the maintainer:
"I want a power up / shut down button for the watcher"; Manual keeps updates going on purpose, so "off" needed its own
control. The look: "red to shut down, green to power on, and it should be a button not just an icon", "no need for the
text on the shutdown button", "need a confirmation dialog on shut down". The place: "put the power button to the
right".
