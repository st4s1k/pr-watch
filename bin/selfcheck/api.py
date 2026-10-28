"""The self-check, a plugin (README.md beside it: what it takes, what it gives, the files it owns): PR Watch's answer
to "am I healthy?", green or one line per problem. Each rule is one function of facts it is given; the top
(bin/healthctl.py) reads the facts and calls them.

It hooks no point. Each name is typed where it is defined; tests/typecheck.py checks the types."""
import sys

sys.dont_write_bytecode = True                         # no __pycache__ next to the code: an app stays as signed
from selfcheck import flow, rules  # noqa: E402

# the rules of the app's own facts: the health lines, a failing step, an error, a rogue session, a session that waits
checks, steps, errors, rogue, waits = rules.checks, rules.steps, rules.errors, rules.rogue, rules.waits
# the flow rules, from the move log and the tables: a key past its limit, a step that did not come, a state that
# GitHub or Jira contradicts (the sides it reads: pr_sides, ticket_sides)
moves, late, missed, truth = flow.moves, flow.late, flow.missed, flow.truth
pr_sides, ticket_sides = flow.pr_sides, flow.ticket_sides
# the answer, its words, and one problem built by hand
verdict, text, problem = rules.verdict, rules.text, rules.problem
