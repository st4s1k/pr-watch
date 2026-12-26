---
name: dev-tools-may-run-linux-rust-checks-on-a-gcp-vm
date: 2026-12-26
section: how-we-build
state: in force
---

# Dev tools may run Linux Rust checks on a GCP VM for pr-watch only (2026-12-26).

`prw-dev` may create, start, and stop a dedicated Google Cloud Linux VM over plain REST and macOS `ssh`, with no `gcloud` CLI installed.
It runs Linux Rust checks and `remote-cargo` builds for `st4s1k/pr-watch` commits only, using a warm persistent disk.
It never acts as a self-hosted GitHub Actions runner on the public repo.

Only `st4s1k/pr-watch` commits go to the VM.
Nothing from `~/.pr-watch`, job repos, Enterprise GitHub, Jira, Slack, or AI login tokens ever touches it.
The VM has no Google Cloud service account attached and opens SSH port 22 only.

The VM stops on its own after an idle timeout via both the devboard watchdog and an in-VM timer.
A monthly spend cap stops starts before credits run out and falls back to GitHub Linux CI or the local Mac.

Why: local Mac cargo checks bottleneck worker count, while GitHub Actions runs take 5 to 18 minutes and evict caches above 10 GB.
An on-demand 16-CPU Spot VM runs checks in under two minutes inside the maintainer's monthly Google Cloud credit, with zero extra apps to install.
The maintainer approved this design, including `remote-cargo` for build agents, on 2026-12-26.
