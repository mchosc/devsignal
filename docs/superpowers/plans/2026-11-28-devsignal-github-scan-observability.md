# DevSignal GitHub Scan Observability Implementation Plan

> **For agentic workers:** Use test-driven development and executing-plans inline. Keep existing work unstaged.

**Goal:** Make slow scans visibly active and failed scans diagnosable without weakening all-time calculations or leaking repository data.

**Architecture:** The explicit GitHub preview emits ordinal stages and duration measurements on stderr; stdout remains the successful result only. A single scoped reporter emits a periodic waiting message. The Git runner distinguishes resource limits from command failures and the fetch path does not retry after a deadline.

**Tech Stack:** Rust standard-library scoped threads/channels, existing isolated Git/gh subprocess runner and transport fixtures.

---

- [x] In `crates/devsignal-cli/tests/activity_github.rs`, require stderr stages `Discovering repositories`, `Repository 1/3: fetching`, `Repository 1/3: analyzing` and labeled fetch/analysis durations; require no private sentinels in either stream. For an ordinary failed fetch after a successful repo, require `Repository 2/2: fetching`, no raw Git diagnostic and empty stdout. In `crates/devsignal-cli/src/activity/git.rs`, assert `collect` returns a specific deadline category distinct from `collect` output-cap behavior. Observe red with `cargo test -p devsignal-cli --locked --offline --test activity_github`.
- [x] In `crates/devsignal-cli/src/main.rs` add a redacted activity resource-limit category. Retain it through API and Git contextual errors, skip the branch probe after a failed fetch due to limits, and ensure probe failures cannot make a repo look empty. In `crates/devsignal-cli/src/activity/github.rs` add stages immediately before auth, discovery, preflight, author lookup, fetch and analysis. Use one reporter for the preview only. Refuse partial percentages on failure. In `activity/github/progress.rs`, isolate the reporter and test that a phase reports waiting before a fixture calculation releases its gate, without holding up completion. Include separate aggregate fetch/analysis durations and no repo strings in progress. Leave synthetic/demo and local clone commands unchanged.
- [x] Update `docs/activity.md`; run fmt, locked offline Clippy, full tests and release build and preserve the index. Ask the operator to rerun locally and use the reported phase or timing numbers to choose the performance optimization. Do not use their credentials or repos. No shallow-history shortcut, cache, chart, upload or automatic reporting in this diagnostic slice.
