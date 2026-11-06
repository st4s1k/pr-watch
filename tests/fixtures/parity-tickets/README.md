# Fixture "parity-tickets"

`parity-quiet`'s repo, with your PR #199 named for a ticket (`API-7`), and a fake Jira (`jira.json`, answered by
`tests/fake-gh/fakejira.py`): the sprint's story API-7 with its subtask, two more stories. The parity run reads My
tickets from both apps against it, and lists every call that changes Jira.
