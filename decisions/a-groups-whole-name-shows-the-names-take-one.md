---
name: a-groups-whole-name-shows-the-names-take-one
date: 2026-10-08
section: product
state: in force
---

# A group's whole name shows: the names take one column as wide as the longest.

At least 70 px, at most a third
of the row; past that, an ellipsis and the whole name on hover. The page measures the names
(`ruleGroups.fit`), and the column follows a rename as you type. The member line and the opened member list start
at it. Never `field-sizing`: a set width wins over it, and the app's WebKit may lack it. About 1.6 KB more
(`dashboard_bytes` raised). Why: the maintainer (2026-10-08) saw "…-dotnet" and "…-java" as "…-d" and "…-ja".
