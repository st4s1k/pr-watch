---
name: an-empty-setting-means-its-default
date: 2026-09-26
section: product
state: in force
---

# An empty setting means its default.

A key missing from `config.json` shows its default in Settings. A field with a
default never blocks Save when empty. It is saved as the default. Your login and the repos stay required. Why: a
config from an older version lacked a newer key, and Save stayed blocked until the user typed a number.
