### 🟢 Reviewed 6a85db7 · nothing to fix

🟩🟩🟩🟩🟩🟩 5 steps done, 1 skipped · 2 min

*Finished 11:53 UTC (14:53 GMT+3)*

<details><summary><b>What the review checked</b> · 8 questions, 18 files, its limits</summary>

#### Checked on purpose

✅ **Does a gift reminder survive a restart?** · AC 4
Yes: each reminder is a saved row, so the next start finds it again.

✅ **Does the mail go out within a minute?** · latency
Yes: the mailer looks every 20 s.

✅ **Does it use the newsletter's mail template?** · ticket
Yes, the same file: only the greeting and the picture differ.

✅ **Does a long list keep its order?** · ticket
Yes, now: the list is sorted by date before it is cut.

✅ **Can the shop change the greeting?** · ticket
Yes: the greeting and its picture are both in Settings.

✅ **Can one customer get two mails?** · the change
No: a sent reminder is marked before the next one is read.

✅ **Does the new test pass every time, beside the others?** · the change
Yes, now: the clock is fixed in the test.

✅ **Is CI green?** · always
Yes, on 6a85db7.

#### Searched broadly

✅ Read all 18 changed files, 742 lines, for anything else: found nothing new.
Both earlier comments are fixed and resolved.

#### Not checked

⚪ The app was not run; the tests ran in CI only.
⚪ Two shops sending at once was read in the code, not tried.
⚪ The newsletter itself did not change and was not read again.

<details><summary>How this review works</summary>

1. **Lock** · holds the merge while the review runs.
2. **Ticket** · reads the story and its acceptance criteria, and writes the questions this change must answer.
3. **Code** · reads every changed file at the PR head, and adds the questions the change itself raises.
4. **Find** · answers each question from the code, searches the rest for anything else, and tries to disprove every problem before saying it.
5. **Comments** · posts one comment per problem, on its line, with a fix.
6. **Verdict** · approves or asks for changes, says what it did not check, and takes the lock off.

</details>

</details>
