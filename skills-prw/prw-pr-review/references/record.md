# Step 8: record it

Read before step 8 of SKILL.md.

## 8. Record it

Ticket folders follow the `jira-ticket` skill: `$TICKETS/<service>/<ROOT-KEY>/`, and a
story under an epic sits at `<service>/<EPIC>/<STORY>/`. Before writing a `WORK.md`, look for it with
`find <tickets_dir>/<service> -name WORK.md` or `ls` in Bash (or the Glob tool where the session has it:
`<tickets_dir>/<service>/*/*/WORK.md`, `<tickets_dir>/<service>/*/WORK.md`).

`$TICKETS/<service>/<ROOT-KEY>/WORK.md`, header line per the `jira-ticket` skill.
**Read it before each round** — other sessions write there. Body:

```markdown
## Scope           PR, author, branch, base, what the ticket asked for; which sub-task owns what;
                  the reference repos' commits read, and any fetch that failed
## Ticket vs PR    | AC | Ticket says | PR does | Verdict |   met / partly / missed / out of scope
## Spec findings   numbered, one problem each, its title (its point in at most 8 words) first, the ticket line it fails,
                  what was posted; UNVERIFIED labelled, never posted; then what the PR adds that the ticket never asked for;
                  one on the PR's title marked "(title)"; none on its description (§4)
## Standards findings   numbered the same way, a code smell marked "possible"; never mixed with the Spec findings
## Checked and clean   what was suspected and disproved, with the evidence; a risky diff's blast radius: what was
                  checked and cleared
## Todo            what is left, and who has to answer
## Unposted   a pass that could not post: each comment's file:line, the head, its full text; the next pass posts or drops them
```

`WORK.md` names no file in a job folder.

The PR holds the conversation; the file holds the reasoning, so the next round does not start from
zero and does not re-chase a ghost.
