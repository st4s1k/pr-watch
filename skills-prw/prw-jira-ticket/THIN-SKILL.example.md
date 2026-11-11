---
name: jira-ticket
description: Read a Jira issue and its parent, save the XML exports under <tickets_dir>, keep a WORK.md there.
when_to_use: 'A ticket key (ABC-123) or Jira link appears: "check the ticket", "read the ticket", "download the ticket / attachments", "start ABC-123", "does the PR match the ticket". Never answer that from the PR title alone.'
---

# jira-ticket (yours)

Your own small skill. PR Watch wrote it once and never reads, replaces or removes it.

Do these in order:

1. Invoke the `prw-jira-ticket` skill and follow it. It is PR Watch's; a release replaces it.
2. Apply the rules below. Where they differ from `prw-jira-ticket`, these win.

## Team rules

Add a rule here when your team has one the shipped skill lacks.
