### 🟢 Reviewed 060e7bb · nothing to fix

🟩🟩🟩🟩🟩🟩 5 steps done, 1 skipped · 2 min

*Finished 11:53 UTC (14:53 GMT+3)*

<details><summary><b>What the review checked</b> · 8 questions, 18 files, its limits</summary>

#### Checked on purpose

✅ **Does a watch survive a pod restart?** · AC 4
Yes: the pending check is a database row another replica claims once `due_at` passes.

✅ **Does the alert fire within one poll interval?** · latency
Yes: the poll runs every 5 s.

✅ **Does it reuse the grading-job poller's shape?** · ticket
Yes, as a pattern: due watches are claimed in batches with a lease, in its own class; no shared component was extracted.

✅ **Does a long batch renew its lease?** · ticket
Yes, now: a heartbeat on its own thread renews it by claim token.

✅ **Are batch size and poll interval set in config?** · ticket
Yes: poll interval, lease and watches per poll are all in application.yaml.

✅ **Can an old claim still close a watch?** · the change
No: only the current claim token can mark it resolved or alerted.

✅ **Does the new test pass every time, beside the others?** · the change
Yes, now: the cancellation poll is parked in test settings.

✅ **Is CI green?** · always
Yes, on 060e7bb.

#### Searched broadly

✅ Read all 18 changed files, 742 lines, for anything else: found nothing new.
Both earlier comments are fixed and resolved.

#### Not checked

⚪ The app was not run; the tests ran in CI only.
⚪ Several replicas claiming at once was read in the code, not tried.
⚪ The grading poller itself did not change and was not read again.

<details><summary>How this review works</summary>

1. **Lock** · holds the merge while the review runs.
2. **Ticket** · reads the story and its acceptance criteria, and writes the questions this change must answer.
3. **Code** · reads every changed file at the PR head, and adds the questions the change itself raises.
4. **Find** · answers each question from the code, searches the rest for anything else, and tries to disprove every problem before saying it.
5. **Comments** · posts one comment per problem, on its line, with a fix.
6. **Verdict** · approves or asks for changes, says what it did not check, and takes the lock off.

</details>

</details>
