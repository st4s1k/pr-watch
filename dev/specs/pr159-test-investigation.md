**Failing checks at `affbba7`**

<details><summary>&nbsp;❌&nbsp;&nbsp;<b>test</b> (required) — infra, not this PR; a re-run should clear it.</summary>
<br>

- What failed: 1 of 4629 tests. `CreateBrandIntegrationTest` never ran: `ContainerLaunch Container startup failed for image apache/kafka-native:4.1.0`. The Kafka container crashed as it launched (`SegfaultHandler caught a segfault in thread ...`, exit code 1), so the wait for `Transitioning from RECOVERY to RUNNING` timed out after 60 s.
- Why it is not the PR: the PR changes only `chart/templates/pdb.yaml` and `chart/values.yaml`, and nothing in `mvn verify` reads the chart. The next test class started the same image in 1 s.
- Main has hit the same crash before: run 365893 (28 Jul) and run 370194 (5 Aug). Run 370194 went red, then green on a re-run of the same commit `8662ef5`.
- Suggestion: nothing to change in this PR. Re-run the failed job of run 402246. If the crash keeps coming back, the Kafka test container needs a fix in a PR of its own; a chart PR cannot fix it.

</details>

<details><summary>&nbsp;❌&nbsp;&nbsp;<b>trivy / scanning</b> (not required: Security Scans runs in audit mode) — main's dependencies, not this PR.</summary>
<br>

- What failed: `trivy fs --exit-code 1` found 13 known vulnerabilities, all in `pom.xml` and `accounts-service/pom.xml`: `jackson-databind` 2.20.1 (5 HIGH, 6 MEDIUM, e.g. CVE-2026-54512) and `spring-boot-starter-actuator` 4.0.1 (2 HIGH: CVE-2026-22731, CVE-2026-22733).
- Why it is not the PR: the PR changes no pom. Both versions come from main's Spring Boot 4.0.1 parent, and the poms have not changed since 22 Sep. The scan reads only the poms (`[pom] Detecting vulnerabilities`), so it never looks at the chart.
- The scan is also unstable. PR #158 has the same base `65b3567` and the same poms, and its run 402235 passed with 0 findings 25 minutes earlier. Four other PRs went red, then green, with no pom change: runs 401231, 395074, 395189 and 393565.
- Suggestion: nothing to do for this PR, and this check does not block the merge. The findings themselves are real and belong to main. A PR of its own could fix them: Spring Boot 4.0.4 or later fixes actuator, and jackson-databind 2.21.7 fixes all 11 jackson findings. Why the scan flips is a question for the owners of the shared `GISD/security-workflow`.

</details>
