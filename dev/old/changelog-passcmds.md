### A review pass does its bookkeeping in two commands
- **Changed** A review pass starts with one command and ends with one, in place of about 20 separate steps (settings
  lookups, claim, lock, status loop, final status, lock off, mark, release). Fewer model turns: reviews cost less
  usage and finish sooner. The lock, its steps and "What the review did" on GitHub look as before.
- **Added** `watch-prs.py start-pass <repo> <pr> <session>`: skips a PR that is closed, your own or already being
  reviewed (exit 3, nothing posted); otherwise claims it, posts the lock, starts the status updates and prints what
  the pass needs. `watch-prs.py end-pass <repo> <pr> <session> <head> [--verdict approve] [--note <file>]` takes the
  lock off (kept shown), approves when asked and it is safe, posts the triage note last, marks the head and releases
  the claim, also when a step fails.
