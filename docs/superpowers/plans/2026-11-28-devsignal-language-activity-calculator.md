# DevSignal Local Language Activity Calculator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an explicitly invoked, read-only local calculator that previews the all-time language shares of author-attributed lines changed across selected clones.

**Architecture:** A dedicated CLI command reads a private selection, uses restricted Git plumbing to read pinned local histories, and passes typed totals into a pure core calculator. The command prints a local preview, not a publishable artifact; it does not call the renderer or load profile config. Leave approval, summary export, publication policy, and a chart to their own later slice.

**Tech Stack:** Pinned Rust 1.99.1, existing Clap/Serde/TOML/tempfile, compatible system Git (verified protocol locally with Git 2.56.1). No new third-party packages or Git library.

---

Source: [all-time language activity design](<../specs/2026-11-28-devsignal-all-time-language-activity-design.md>). This implements phase 1 only. The engine checkout already has uncommitted G1/G2 work on `main`. Preserve it. No new branch without agreement, no staged files, commit, push, GitHub/API calls, private-repo access by the implementer, or changes to `mchosc/mchosc`. Automated tests must construct all repos under temporary directories and use synthetic names only. Baseline verification uses the existing dependency cache and `cargo test --workspace --locked --offline` before editing.

## File ownership

| File | Responsibility |
| --- | --- |
| `crates/devsignal-core/src/lib.rs`, `crates/devsignal-core/src/activity.rs` | Closed language vocabulary, exclusion and rounding rules; no OS, Git, or credentials |
| `crates/devsignal-cli/src/activity.rs` | Private selection parsing and CLI report; no renderer dependency in this module |
| `crates/devsignal-cli/src/activity/git.rs`, `crates/devsignal-cli/src/activity/git/diff.rs` | Bounded restricted subprocesses, repo preflight, revision and numstat parsing |
| `crates/devsignal-cli/src/main.rs`, `crates/devsignal-cli/src/commands.rs` | Wire the explicit subcommand without altering normal build/preview |
| `crates/devsignal-cli/Cargo.toml`, `Cargo.lock` | Add the existing TOML dependency and move the already-locked tempfile to normal CLI dependencies |
| `crates/devsignal-cli/tests/activity.rs`, `crates/devsignal-cli/tests/activity/support.rs` | Synthetic history integration, redaction and reference invariants |
| `docs/activity.md`, `README.md` | Local instructions, methodology, limitations, no publication claims |

### Task 1 — Preview semantics and pure computation

- [x] **Assert a red pure-core test.** Add tests next to the new module. Use a compiling shell returning an empty vector before implementing the algorithm:

  ```rust
  #[test]
  fn largest_remainder_is_stable_and_preserves_unclassified() {
      let mut totals = Totals::new();
      for label in [Language::Rust, Language::Python, Language::Unclassified] {
          totals.insert(label, 1);
      }
      assert_eq!(percentages(&totals).unwrap(), vec![
          Share { language: Language::Python, percent: 34 },
          Share { language: Language::Rust, percent: 33 },
          Share { language: Language::Unclassified, percent: 33 },
      ]);
      assert!(percentages(&Totals::new()).unwrap().is_empty());
  }
  ```

  Run `cargo test -p devsignal-core --locked --offline largest_remainder_is_stable_and_preserves_unclassified`; expect the first assertion to fail before the algorithm, not a compile error.

- [x] **Implement the closed vocabulary and allocation.** Core surface:

  ```rust
  use std::collections::BTreeMap;

  #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
  pub enum Language {
      C, Cpp, Css, Go, Html, Java, JavaScript, Kotlin, Php, Python,
      Ruby, Rust, Shell, Sql, Swift, TypeScript, Vue, Unclassified,
  }
  #[derive(Debug, PartialEq, Eq)]
  pub struct Share { pub language: Language, pub percent: u8 }
  #[derive(Debug)]
  pub struct Overflow;
  pub type Totals = BTreeMap<Language, u128>;
  pub fn percentages(totals: &Totals) -> Result<Vec<Share>, Overflow> {
      let sum = totals.values().try_fold(0u128, |sum, &count| sum.checked_add(count)).ok_or(Overflow)?;
      if sum == 0 { return Ok(Vec::new()); }
      let mut rows = Vec::new();
      for (&language, &count) in totals.iter().filter(|(_, count)| **count > 0) {
          let scaled = count.checked_mul(100).ok_or(Overflow)?;
          rows.push((language, count, scaled / sum, scaled % sum));
      }
      rows.sort_unstable_by_key(|row| (std::cmp::Reverse(row.3), row.0.label()));
      let remainder = 100 - rows.iter().map(|row| row.2).sum::<u128>();
      for row in rows.iter_mut().take(remainder as usize) { row.2 += 1; }
      rows.sort_unstable_by_key(|row| (std::cmp::Reverse(row.2), std::cmp::Reverse(row.1), row.0.label()));
      Ok(rows.into_iter().map(|(language, _, percent, _)| Share { language, percent: percent as u8 }).collect())
  }
  ```

  `Language::label()` is a fixed `match` using display names (`C++`, `CSS`, `Go`, `HTML`, `Java`, `JavaScript`, `Kotlin`, `PHP`, `Python`, `Ruby`, `Rust`, `Shell`, `SQL`, `Swift`, `TypeScript`, `Vue`, `Unclassified`, plus `C`). `classify(path: &[u8]) -> Language` uses case-insensitive final basename suffix only: `c` → C; `cc/cpp/cxx/hpp/hxx` → C++; `css/scss` → CSS; `go`, `html/htm`, `java`, `kt/kts`, `js/jsx/mjs/cjs`, `php`, `py/pyi`, `rb`, `rs`, `sh/bash/zsh`, `sql`, `swift`, `ts/tsx/mts/cts`, `vue` → matching labels; otherwise Unclassified. Ambiguous `.h` is Unclassified. Work with raw bytes, never convert raw filenames to display strings. `excluded(path: &[u8], prefixes: &[String]) -> bool` rejects any `vendor`, `node_modules`, `generated`, `third_party`, `target`, `dist`, or `build` path component (ASCII case-insensitive), plus configured exact file/directory prefixes compared at slash boundaries (case-sensitive Git paths). Explicit empty data, punctuation/non-UTF-8 basename handling, default exclusions vs close-but-distinct names, and sum/scale overflow deserve tests. Re-run focused tests green.

### Task 2 — Read only explicitly selected Git history

- [x] **Write integration tests before wiring behavior.** In `tests/activity.rs`, define `run_activity()` using `Command::new(env!("CARGO_BIN_EXE_devsignal"))` and args `activity preview --selection <fixture config path>`; point every test to a temporary directory. The support module runs `git init --template= --initial-branch=main`, creates/changes fixture files with `fs::write`, then runs `git add --all` and `git -c user.name=Fixture -c user.email=author@example.invalid -c commit.gpgsign=false commit -m fixture` with a cleared Git configuration and deterministic synthetic author/committer dates. For the first case, make the root commit add three Rust lines, then replace one of those lines using the secondary approved author (one Rust addition plus one deletion), then add five Python lines as the approved author. Add a later change attributed to `unrelated@example.invalid`, and an unmerged branch commit attributed to the approved author. Both must not affect the result. Make an ordinary local clone of the same source and select both `refs/heads/main` tips. Expect exactly `Python  50%` then `Rust  50%` in the human preview; require no synthetic sentinel path, author, or filename. With the current CLI expect exit 2 and no preview. Run `cargo test -p devsignal-cli --test activity --locked --offline` and observe that red before adding the command.

- [x] **Define the private selection boundary.** In `src/activity.rs` use `#[derive(serde::Deserialize)]` and `#[serde(deny_unknown_fields)]` on both shapes:

  ```rust
  #[derive(serde::Deserialize)]
  #[serde(deny_unknown_fields)]
  struct Selection {
      schema_version: u32,
      authors: Vec<String>,
      repositories: Vec<Repository>,
      #[serde(default)]
      exclude_paths: Vec<String>,
  }
  #[derive(serde::Deserialize)]
  #[serde(deny_unknown_fields)]
  struct Repository { path: std::path::PathBuf, default_ref: String }
  ```

  Use `toml.workspace = true`, `serde.workspace = true`, and move `tempfile.workspace = true` into CLI dependencies; refresh the lock with `cargo metadata --offline --format-version 1`, then build locked. Selection is a caller-specified regular, non-symlink UTF-8 file ≤64 KiB (limit the read after open). Accept version 1, 1–32 distinct author emails (nonempty segments around one `@`, no whitespace/controls or display name, ≤254 ASCII bytes; match raw `%ae` exactly), 1–32 absolute directory paths and 0–128 exclusion prefixes, each via core's relative path policy. Require exactly named local branch or remote-tracking ref under `refs/heads/` or `refs/remotes/` and validate with `git check-ref-format`. No revision expressions, no implicit `HEAD`, no repo discovery. One run-wide exclusion set keeps shared commit classification independent of clone order. Keep config input and Git stderr out of diagnostics; never derive Debug for private selections. Add red invalid-input and no-output-on-error cases before wiring the boundary.

- [x] **Implement the narrow Git runner.** `Git::run` receives argument arrays rather than a shell string, an optional absolute `--git-dir`, an optional object directory, and a run-wide `Instant` deadline. Clear the child environment, supply `PATH` only from absolute entries (standard system fallback if unset), `LC_ALL=C`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_ATTR_NOSYSTEM=1`, `GIT_OPTIONAL_LOCKS=0`, `GIT_TERMINAL_PROMPT=0`, and `GIT_ALLOW_PROTOCOL=`. Always pass `--no-pager --no-lazy-fetch --no-replace-objects`, discard child stderr, set stdin null. Start with a capability probe `git --no-lazy-fetch --no-replace-objects --version`; if unsupported, return a generic upgrade error rather than dropping the flags. Restrict this first slice to Unix hosts and standard full clones with regular `.git` directories and normal local object stores; refuse `.git` indirection, alternate stores (`objects/info/alternates`, `objects/info/http-alternates`), promisor packs, grafts, and shallow clones. Selections must be trusted local clones, not untrusted `.git` dirs obtained from someone else. Only use original metadata Git commands for shallow/format/ref resolution. Perform history and diff in a fresh mode-0700 `tempfile::TempDir` bare work area initialized with `git init --bare --template= --object-format=<sha1-or-sha256>`. Set `GIT_OBJECT_DIRECTORY` to the selected original objects directory only after scratch initialization; its bare metadata, not the original clone's diff config, applies. Do not copy any objects or write anything into the selected clone.

  Resolve the explicit ref to a single full lowercase hex commit ID (`git rev-parse --verify --end-of-options <ref>^{commit}`); detect the storage hash via `rev-parse --show-object-format`. Reject incomplete histories with `git rev-list --objects --no-object-names --missing=error <oid> --` in the scratch Git directory; require expected full-length OID lines. Bind each run to the resolved tips. Use a bounded stdout reader thread (`Read::take(cap + 1)`) with child `try_wait` and a shared 300-second deadline, 32 MiB per child output, at most 100,000 listed commits per selection and 30,000 analyzed unique commits across selections. On cap or deadline, kill/reap the child and fail closed; don't output partial success. No long-lived caches or subprocess output files. Check budgets before advancing, and unit-test reader boundary, expiry/kill and malformed frame results; do not introduce a new async runtime.

- [x] **Implement exact author and diff records.** In the scratch bare context the verified protocols are:

  ```text
  log -z --no-merges --no-notes --no-show-signature --format=%H%x00%ae <full-oid> --
  diff-tree -r --root --no-commit-id --no-ext-diff --no-textconv --ignore-submodules=all --raw --numstat -z -M --diff-algorithm=myers <full-oid> --
  ```

  Split log stdout on NUL into ID/email pairs; require final NUL unless output is empty, validate every ID's length/hex, match emails by exact bytes and dedup using `(hash format, OID)` before counting. Empty output is valid when no commits match; absence of a resolved branch is not. Remain reachable through merges but count no merge diff. Diff output has raw records first, then numstat records. Strictly parse raw headers `:oldmode newmode oldoid newoid status\0path\0[rename-target\0]` into a map keyed by old/new path pair (same path both sides except rename). Parse numstat as `added TAB deleted TAB path NUL`; if the path field is empty, consume two further NUL-delimited path tokens for a rename. Use `splitn(3, TAB)` so tabs in a path survive. Reject duplicate/malformed/incomplete records or a raw/numstat mismatch. Binary diff records are `- TAB -` and contribute no lines. Use raw modes `100644` or `100755` to count only regular Git blob sides; deletions classify old path, additions classify new path. A zero-content rename is zero; for detected changed renames, classify each side independently. Set a bounded rename candidate limit with `-l1000`; Git can fall back to add/delete for changes it does not pair. Document that exact object deduplication is not patch equivalence and rename similarity is heuristic. In scratch mode use built-in Git binary detection, not repository-supplied helpers or attributes. Checked accumulation per language must reject overflow, not saturate.

  Regression cases: root, deletion, pure rename, partial rename across languages, binary, Git symlink target changes, default/explicit exclusions, unknown suffix, shallow via `git clone --depth 1 file://...` against a fixture, and deliberately missing tree/blob in synthetic objects using a temp test clone. Add a deliberately configured external diff/textconv test helper that only writes a synthetic sentinel marker; assert it is not invoked. Assert one unchanged approved repo's refs and metadata file list before/after, no writes in CLI cwd, no attr influence from a worktree, no repo/path/email/tip in preview or error, nonzero exit on any failed input even after a successful earlier repo, and target order stability. No real paths, histories, credentials, or network remotes in tests.

### Task 3 — Expose and verify the local-only preview

- [x] **Wire CLI dispatch.** Add `Activity { #[command(subcommand)] command: ActivityCommand }` and `enum ActivityCommand { Preview { #[arg(long)] selection: PathBuf } }`. Existing global `--config` is not read by `activity`. Success stdout starts with `My coding activity by language — All time (local preview)` and a scope caption explaining reachable default-branch work, additions plus deletions, and not time or effort. Use `format!("{}  {}%\n", row.language.label(), row.percent)`. Include a static reminder that no publication is performed and percentages are not anonymous. If no eligible lines, print `No eligible authored lines changed.` instead of a chart. Invalid selection exits 2; inaccessible/incomplete Git data or exceeded budget exits 5 with static `DS_ACTIVITY` diagnostics, for example `selected history is shallow; use a full local clone` or `could not read complete local Git history`. Only observable errors should appear; never print raw Git stderr or paths or use an implicit selection. Don't create even a local summary file, change any strict-public schema or build/check/demo code, or add summary approval/export yet. Re-run focused CLI acceptance tests.

- [x] **Document the actual local workflow.** Add `docs/activity.md` and link it from the CLI quickstart section. Example selection (the placeholder paths and identity are clearly synthetic):

  ```toml
  schema_version = 1
  authors = ["author@example.invalid", "secondary@example.invalid"]
  exclude_paths = ["test/fixtures", "src/autogenerated"]

  [[repositories]]
  path = "/absolute/path/to/local-clone"
  default_ref = "refs/remotes/origin/main"
  ```

  `devsignal activity preview --selection "$HOME/.config/devsignal/activity.local.toml"` is an explicit user operation only. Document a user-owned selection outside Git and preferably mode 0600, exact email matching (no mailmap), full clone/Git capability requirements, extension-based classification, Git rename and binary limits, budgets, sensitive inference, no live sync and no auto-publication. No token, GitHub Actions job, or automatic repo discovery is needed.

- [x] **Run the verification gate.** From the engine workspace, run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, `cargo build --workspace --release --locked --offline`, and inspect `git diff --check`, status, and both tracked and new paths. Re-run the command against a synthetic fixture containing misleading author/path sentinels and an excluded private-named file. Check that normal `build --demo` still never reads the activity selection. Record exact count and current Git/platform; separate Git compatibility not run from bugs. Use the pinned RustSec audit tool if already available; record absence rather than implying an audit. Leave implementation unstaged/uncommitted and give the user tested local instructions. Only a separately approved phase can create a publishable summary or change profile content.

## Upstream references

- [Git command isolation flags](https://git-scm.com/docs/git)
- [Git traversal and missing objects](https://git-scm.com/docs/git-rev-list)
- [Git diff-tree raw and numstat stream formats](https://git-scm.com/docs/git-diff-tree)

Planning probes used a temporary synthetic repository, verified isolated Git object reads, and observed raw+numstat framing for a root commit containing a binary blob and an edited cross-extension rename. This is evidence for the command protocol, not for an implemented calculator.

## Local verification

On macOS ARM64 with Rust 1.99.1 and Git 2.56.1, formatting, locked offline Clippy, 94 workspace tests, release build and lockfile verification passed. The release preview returned synthetic Rust 75% / Python 25% without including fixture identifiers or modifying refs or writing a report. Only synthetic histories were exercised. No local RustSec audit tool or hosted verification for these changes. No staging, commit or push.
