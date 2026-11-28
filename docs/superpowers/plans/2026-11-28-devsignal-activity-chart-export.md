# DevSignal Activity Chart and Reviewed Summary Implementation Plan

> **For agentic workers:** Execute inline with test-driven development and verification; keep work unstaged and never use the operator's private repositories.

**Goal:** Preview a chart of recognized languages locally and export only the exact chart data the operator reviewed.

**Architecture:** The existing line accumulator constructs a versioned summary without including raw data. The preview renders a static, restricted SVG and writes the same summary as a draft in a new private, gitignored directory. Export validates the draft and its SHA-256 and creates a new file only; the same strict reader and renderer support an offline consumer. Leave demo and profile publication unchanged.

**Tech Stack:** Existing Rust, serde/serde_json, sha2, tempfile, quick-xml SVG writer, and isolated Git fixtures.

---

### Task 1 — Scope and contract

- [x] Test `activity preview --selection <synthetic> --chart-preview` in `crates/devsignal-cli/tests/activity_chart.rs`. Use two recognized languages and an unclassified file. Expect the existing terminal percentages, a new owner-only `.devsignal/activity-chart-*` directory containing `chart.svg` and `summary.draft.json`, and an exact approval fingerprint. Verify no fixture names leak, wrong digest rejects the draft, edited drafts fail original approval, successful export matches bytes and existing output is preserved. Run `cargo test -p devsignal-cli --locked --offline --test activity_chart` and observe unsupported command failures before implementation.

### Task 2 — Strict summary and chart

- [x] In `crates/devsignal-core/src/activity_summary.rs`, construct v1 `{"schema_version":1,"recognized_percent":15,"languages":[{"language":"Python","percent":67},{"language":"Rust","percent":33}]}` using exact eligible counts and largest remainder among recognized languages only. Use half-up rounding for recognized coverage; no draft for zero recognized lines. Accept only v1, coverage 0–100, nonempty ordered canonical language rows, unique labels, positive integer percentages summing to 100, and no unknown or duplicate fields. Test a chart with exact nonzero coverage rounding to zero, and reject privacy sentinels or invalid rows privately.
- [x] In `crates/devsignal-render/src/svg/activity.rs`, reuse `Canvas` and the light palette. Text and accessible description explain all-time added/deleted line shares within recognized languages; the footer gives rounded coverage, or less than 1% when positive coverage rounds to zero. The same renderer serves draft and offline render. Do not modify the existing demo renderer or data.

### Task 3 — Enforced review and verification

- [x] In `crates/devsignal-cli/src/main.rs`, group the two preview flags (`--explain-unclassified`, `--chart-preview`) for GitHub and local analysis; reject either with `--list`. In `activity/chart.rs`, write a draft and its SVG to a mode-0700 new directory under an unlinked `.devsignal` directory and print their paths and the approval digest. `activity chart export --draft PATH --approve HEX --out PATH` must read a bounded regular file without following its final symlink, validate exact canonical bytes and digest, and atomically create a new file without replacing any existing path. `activity chart render --summary PATH` validates and prints SVG offline. Never store or render raw diagnostic input or scope metadata. Run redacted private-sentinel, tampering, no-overwrite, empty chart and offline render regressions.
- [x] Update `docs/activity.md` and `README.md`; verify formatting, Clippy, all locked offline tests, and release build. Do not touch the profile repository, configure Actions, commit or push.
