# DevSignal Parallel GitHub Fetch Implementation Plan

> **For agentic workers:** Execute inline with test-driven development and offline verification. Keep the index unchanged.

**Goal:** Reduce cold-scan wall time without changing scope, history completeness, or the final percentages.

**Architecture:** Start up to four scoped repo fetch workers. Send each completed bare temp repository over a zero-capacity rendezvous channel to one existing `Measurement`, so commits remain deduplicated across all repos. At most four fetch-worker stores plus one store in analysis exist at once. Give the scan a bounded 20-minute end-to-end budget (offline mode stays five minutes); cancel and reap pending children after the first failure. No disk cache and no publication.

**Tech Stack:** Existing Rust standard-library threads and channels, isolated Git commands, and temp storage.

---

In the operator's anonymized timings, fetch accounted for roughly three quarters of completed work before the scan hit its five-minute deadline during a download. No full-account speed is predicted from that sample.

- [x] `crates/devsignal-cli/tests/activity_github.rs`: gate one fixture fetch on a marker produced by a different fetch; serial code must fail, and the new scan must keep identical rounded totals from the same histories. Gate a failing fixture on a sibling that is sleeping, then prove the process returns with empty stdout without waiting for the sleeper. Check progress ordinals and existing exclusion, temp permission and credential isolation assertions.
- [x] `crates/devsignal-cli/src/activity/git.rs`: pass one shared optional cancellation flag into child collection for the fetch workers and their analyzer, poll it in the bounded stdout wait and exit wait, and kill/reap the process group (already implemented) on cancellation. No changes to Git history/diff commands. Keep an overall deadline, not unbounded retries.
- [x] `crates/devsignal-cli/src/activity/github.rs` and `activity/github/scan.rs`: use `thread::scope`, an atomic next ordinal, `sync_channel(0)`, and one consumer. A successful fetch carries its isolated `TempDir`, branch status and duration. The consumer analyzes as they arrive and alone updates totals. Publish fetch failures outside the rendezvous channel and signal the shared stop immediately, even if the analyzer is busy. Drop the success receiver and join workers before reporting the first fetch failure. Analysis failures also cancel workers. Distinguish budget/fetch errors and empty repos as before. Raise GitHub-only overall deadline to 20 minutes; process other waits remain bounded by the same deadline.
- [x] `crates/devsignal-cli/src/activity/github/progress.rs`: track active repository stages by ordinal plus discovery, even when other repos start/complete. Periodic waiting markers contain no repo names. Report total stage worker time and separately scan wall time to avoid interpreting overlapped timings as elapsed.
- [x] Update `docs/activity.md`, run formatting, locked offline Clippy/tests and release build, verify index unchanged. The synthetic fixture gate models latency and tests actual overlap, not live throughput; request a retry using the real scope locally.
