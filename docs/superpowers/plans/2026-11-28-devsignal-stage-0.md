# DevSignal Stage 0 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement DS-BOOT-01: a locally verified Rust engine foundation, ready for the separate hosted G0 review.

**Architecture:** Use a dependency-free, virtual Cargo workspace with core, GitHub, render, and CLI crates. CI is read-only; tests run offline after the toolchain is installed, and a separate check audits the lockfile against RustSec.

**Tech Stack:** Rust 1.99.1, edition 2024, Cargo resolver 3, rustfmt, Clippy, GitHub Actions, cargo-audit 0.23.0.

---

Design: [DevSignal Stage 0](<../specs/2026-11-28-devsignal-stage-0-design.md>). Target: existing `mchosc/devsignal` checkout. Do not modify `mchosc/mchosc`, create a remote, change settings, stage changes for commit, commit, or push without separate authorization. Leave configuration, rendering, GitHub API integration, and publication out of Stage 0.

## File map

| File(s) | Responsibility |
| --- | --- |
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Workspace membership, shared policy, reproducible resolution, toolchain |
| `crates/devsignal-core/{Cargo.toml,src/lib.rs}` | Domain/analytics crate boundary |
| `crates/devsignal-github/{Cargo.toml,src/lib.rs}` | Provider adapter boundary |
| `crates/devsignal-render/{Cargo.toml,src/lib.rs}` | Renderer boundary |
| `crates/devsignal-cli/{Cargo.toml,src/main.rs,tests/bootstrap.rs}` | Binary, bootstrap behavior, integration test |
| `.gitignore`, `README.md`, `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md` | Repository conventions, license, onboarding and disclosure |
| `docs/adr/001-cli-first.md` through `docs/adr/006-no-p0-server.md` | Six scoped architectural decisions |
| `.github/workflows/ci.yml` | Read-only Linux/macOS checks and RustSec audit |

## Task 1: Compile the workspace and exercise the binary contract

**Files:** workspace and crate files from the first five rows above.

- [x] **Preflight.** The maintainer approved implementing this bootstrap in the existing `main` checkout instead of creating a worktree or branch. Preserve the uncommitted design and plan. Run `git status --short --branch`, `git remote -v`, and `git ls-files`; verify the engine remote and that there is no existing Cargo project to overwrite. Before creating files, run:

  ```sh
  export PATH="$HOME/.cargo/bin:$PATH"
  rustup run 1.99.1 rustc --version
  rustup run 1.99.1 cargo --version
  rustup component list --installed --toolchain 1.99.1
  ```

  Expect Rust and Cargo 1.99.1 with `rustfmt` and `clippy` installed. Do not alter the user's shell startup files.

- [x] **Add the workspace manifest and toolchain.** Root `Cargo.toml`:

  ```toml
  [workspace]
  members = [
      "crates/devsignal-cli",
      "crates/devsignal-core",
      "crates/devsignal-github",
      "crates/devsignal-render",
  ]
  resolver = "3"

  [workspace.package]
  version = "0.0.0"
  edition = "2024"
  publish = false
  license = "MIT"

  [workspace.lints.rust]
  unsafe_code = "forbid"
  ```

  Root `rust-toolchain.toml`:

  ```toml
  [toolchain]
  channel = "1.99.1"
  profile = "minimal"
  components = ["clippy", "rustfmt"]
  ```

- [x] **Add the package manifests and initial targets.** Use this exact skeleton for each library, with the `name` matched to `crates/devsignal-core`, `crates/devsignal-github`, or `crates/devsignal-render`:

  ```toml
  [package]
  name = "devsignal-core"
  version.workspace = true
  edition.workspace = true
  publish.workspace = true
  license.workspace = true

  [lints]
  workspace = true
  ```

  Write the following one-line crate docs to the respective `src/lib.rs` files: `//! DevSignal domain, configuration, privacy, and analytics boundary.`, `//! DevSignal GitHub provider boundary.`, and `//! DevSignal rendering and output validation boundary.` Add no cross-crate dependencies until used.

  `crates/devsignal-cli/Cargo.toml`:

  ```toml
  [package]
  name = "devsignal-cli"
  version.workspace = true
  edition.workspace = true
  publish.workspace = true
  license.workspace = true

  [[bin]]
  name = "devsignal"
  path = "src/main.rs"

  [lints]
  workspace = true
  ```

  Initial `crates/devsignal-cli/src/main.rs` for the red test: `fn main() {}`. Run `cargo generate-lockfile --offline`; expect `Cargo.lock` listing only the four workspace packages and no registry sources.

- [x] **Add the failing integration tests.** `crates/devsignal-cli/tests/bootstrap.rs`:

  ```rust
  use std::process::Command;

  #[test]
  fn identifies_the_bootstrap_without_credentials() {
      let output = Command::new(env!("CARGO_BIN_EXE_devsignal"))
          .env_clear()
          .output()
          .expect("run devsignal");
      assert!(output.status.success());
      assert_eq!(output.stdout, b"DevSignal engine bootstrap\n");
      assert!(output.stderr.is_empty());
  }

  #[test]
  fn rejects_unimplemented_commands_without_echoing_arguments() {
      let output = Command::new(env!("CARGO_BIN_EXE_devsignal"))
          .env_clear()
          .args(["fetch", "synthetic-sensitive-argument"])
          .output()
          .expect("run devsignal");
      assert_eq!(output.status.code(), Some(2));
      assert!(output.stdout.is_empty());
      assert_eq!(output.stderr, b"DevSignal commands are not available yet.\n");
  }
  ```

  Run `cargo test -p devsignal-cli --test bootstrap --locked --offline`; expect two assertion failures, not a compile or setup failure.

- [x] **Implement the bootstrap entry point.** Replace `crates/devsignal-cli/src/main.rs` with:

  ```rust
  use std::{env, process::ExitCode};

  fn main() -> ExitCode {
      if env::args_os().nth(1).is_some() {
          eprintln!("DevSignal commands are not available yet.");
          return ExitCode::from(2);
      }

      println!("DevSignal engine bootstrap");
      ExitCode::SUCCESS
  }
  ```

  Run `cargo test -p devsignal-cli --test bootstrap --locked --offline` again; expect two passing tests. No version flag or Stage 1 command is promised here. Leave all changes uncommitted.

## Task 2: Add repository conventions and decisions

**Files:** `.gitignore`, `README.md`, `LICENSE`, `CONTRIBUTING.md`, `SECURITY.md`, and the six ADRs below.

- [x] **Add ignore rules.** Use this root `.gitignore`:

  ```gitignore
  /target/
  /.devsignal/
  .env
  .env.*
  !.env.example
  *.pem
  *.key
  ```

  Run `git check-ignore target/debug/devsignal .devsignal/snapshot.json .env .env.local local.key`; expect all five paths listed. Run `git check-ignore Cargo.lock`; expect exit 1 (not ignored). Still review config, fixtures and artifacts for secrets; `.gitignore` is not a scanner.

- [x] **Add the license.** Use the verbatim [OSI MIT license text](https://opensource.org/license/mit), beginning with `MIT License` and `Copyright (c) 2026 DevSignal contributors`. Check attribution against the design and `license = "MIT"` in the workspace manifest.

- [x] **Replace the one-line README** with:

  ````markdown
  # DevSignal

  DevSignal is a Rust engine for generating a developer portfolio from curated data. The first product milestone is an offline Command Centre demo with static Markdown and SVG.

  This checkout currently contains the engine bootstrap. The demo, GitHub collection, and profile publication are not yet available.

  ## Development

  Install Rustup and put its binaries on your `PATH`. The pinned workspace toolchain includes rustfmt and Clippy.

  ```sh
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked --offline -- -D warnings
  cargo test --workspace --locked --offline
  cargo build --workspace --release --locked --offline
  ```

  The workspace has no third-party runtime dependencies at bootstrap. Toolchain installation and the separate RustSec audit can require network access.

  See [contributing](CONTRIBUTING.md), [security reporting](SECURITY.md), and the [MIT license](LICENSE).
  ````

- [x] **Add `CONTRIBUTING.md`** with:

  ```markdown
  # Contributing

  Keep changes small and tied to a requirement or stage gate. Before requesting review, run the formatting, Clippy, test, and release-build checks in the README. Keep tests offline and deterministic; use synthetic fixtures for restricted or adversarial input.

  Justify new direct dependencies, minimize enabled features, review transitive sources, licenses and RustSec advisories, and include the resulting lockfile changes. Do not add unsafe code, commit credentials or raw API data, or publish unreviewed editorial content. Record changes to architecture or privacy decisions in an ADR.
  ```

- [x] **Add `SECURITY.md`** with:

  ```markdown
  # Reporting a vulnerability

  Use GitHub private vulnerability reporting on this repository if the Security tab offers it. If it does not, ask how to contact a maintainer privately without including vulnerability details. Do not open a public issue containing secrets, confidential metadata, or exploit details.

  In a private report, include the affected revision, a description of the impact, and a minimal reproduction using synthetic data. If you have exposed a credential, revoke it promptly and do not send it in the report.
  ```

- [x] **Add the ADRs.** For each row, write `# ADR NNN: Title`, a blank line, `**Status:** Accepted for bootstrap.`, a blank line, then the decision and consequence verbatim as separate paragraphs. These record architecture, not completed features.

  | File | Title | Decision | Consequence |
  | --- | --- | --- | --- |
  | `docs/adr/001-cli-first.md` | Rust CLI-first modular monolith | Use one Rust CLI process with separate core, provider, rendering, and composition boundaries. | Core stays independent of GitHub and rendering. Introduce no plugin runtime or service boundary for P0. |
  | `docs/adr/002-privacy.md` | Strict public by default | Enforce explicit repository approval and independently verified public visibility. No provider calendar or contribution totals are collected in strict mode. | Aggregate activity is a separate opt-in capability requiring public-equivalent access and a clear disclosure; leave it off when that access cannot be established. |
  | `docs/adr/003-static-outputs.md` | Static self-contained outputs | Generate Markdown and self-contained SVG ahead of time; give each visual a text alternative. | Visitors do not query a live API or third-party widget. Renderers consume typed public-safe data, not raw provider responses. |
  | `docs/adr/004-engine-consumer.md` | Separate engine and consumer repositories | Develop the reusable engine in `mchosc/devsignal`. The profile at `mchosc/mchosc` is a separate consumer of a reviewed pin. | Engine development does not modify or publish the profile; personal data and editorial decisions stay in the consumer's approved configuration. |
  | `docs/adr/005-publication-gate.md` | Explicit publication gate | Keep collection, offline rendering, validation, and export separate. Make export dry-run by default and require fresh public visibility checks before production apply. | A demo cannot authorize live publication; failed verification blocks publication. The CLI does not push git commits. |
  | `docs/adr/006-no-p0-server.md` | No P0 database or runtime server | Use a local CLI with staged files and static output. Require neither a running backend nor a database. | Local previews and automated generation are optional workflows around the engine, not runtime dependencies for visitors. |

- [x] **Review the documentation batch.** Check that all linked files exist, the reporting text does not claim a channel is enabled, all six decisions are present, and no text claims an unimplemented capability, a cleared name, or a public release. Leave changes uncommitted.

## Task 3: Add and review read-only CI

**File:** `.github/workflows/ci.yml`.

- [x] **Verify provenance before copying the pins.** The [checkout release](https://github.com/actions/checkout/releases/tag/v7.0.1) maps to a [verified upstream commit](https://github.com/actions/checkout/commit/3d3c42e5aac5ba805825da76410c181273ba90b1). [RustSec's cargo-audit 0.23.0 release](https://github.com/rustsec/rustsec/releases/tag/cargo-audit%2Fv0.23.0) matches [crates.io](https://crates.io/crates/cargo-audit/0.23.0); the registry reports Rust 1.88 minimum and no yank. Confirm the tag and installed Cargo metadata independently if either pin changes. See [GitHub Actions security guidance](https://docs.github.com/en/actions/reference/security/secure-use) and [runner image availability](https://github.com/actions/runner-images#available-images).

- [x] **Add the workflow.** Run offline workspace checks on Linux and macOS; audit once on Linux, isolated from the test job. Use the runner's `rustup`. Keep credentials out of the working tree.

  ```yaml
  name: CI

  on:
    pull_request:
    push:
      branches: [main]

  permissions:
    contents: read

  jobs:
    workspace:
      runs-on: ${{ matrix.os }}
      timeout-minutes: 15
      strategy:
        matrix:
          os: [ubuntu-24.04, macos-15]
      steps:
        - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
          with:
            persist-credentials: false
        - name: Install pinned Rust toolchain
          run: rustup toolchain install 1.99.1 --profile minimal --component clippy,rustfmt --no-self-update
        - run: cargo fmt --all -- --check
        - run: cargo clippy --workspace --all-targets --locked --offline -- -D warnings
        - run: cargo test --workspace --locked --offline
        - run: cargo build --workspace --release --locked --offline

    audit:
      runs-on: ubuntu-24.04
      timeout-minutes: 20
      steps:
        - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
          with:
            persist-credentials: false
        - name: Install pinned audit tool
          working-directory: ${{ runner.temp }}
          run: |
            rustup toolchain install 1.99.1 --profile minimal --no-self-update
            cargo +1.99.1 install --locked --version '=0.23.0' cargo-audit
        - name: Audit workspace lockfile
          run: cargo +1.99.1 audit --file Cargo.lock
  ```

- [x] **Run a static workflow review.** If `actionlint` is available, run `actionlint .github/workflows/ci.yml` and expect no findings. If it is absent, report that limitation without installing it implicitly. Confirm `pull_request`, not `pull_request_target`; no secret references or publish step; `contents: read`; both checkout steps use the same verified SHA and do not persist credentials; the audit install runs outside the checkout; and `--offline --locked` applies to workspace tests. Leave changes uncommitted.

## Task 4: Verify locally and hand off G0

**Files:** review the complete Stage 0 change set; no extra deliverables.

- [x] **Run fresh verification using the workspace pin.** From the engine root:

  ```sh
  export PATH="$HOME/.cargo/bin:$PATH"
  rustc --version
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked --offline -- -D warnings
  cargo test --workspace --locked --offline
  cargo build --workspace --release --locked --offline
  cargo generate-lockfile --locked --offline
  ./target/release/devsignal
  ```

  Expect Rust 1.99.1, exit 0 from each command, two passing integration tests, and `DevSignal engine bootstrap` from the built binary. No files should change as a result of the locked commands except ignored build outputs. If `cargo-audit` is installed on the active `PATH`, run `cargo audit --file Cargo.lock` and record the result and audit tool version; report if it is missing or unable to update its database rather than claiming an audit pass.

- [x] **Review final scope.** Run `git diff --check` for tracked edits and `git status --short --branch --untracked-files=all` to enumerate every changed file, including new ones. Read the new files, confirm the lockfile has only local packages, and check against the file map. Ask for code review before any integration. Do not commit or push under the current approval.

- [ ] **Track the hosted gate separately.** Report the actual local command outcomes and security/CI limitations. Ask the maintainer for an authorized CI run on a reviewed engine revision if no hosted run exists. Once authorized, inspect workflow conclusions for that exact revision on Linux, macOS, and the audit job. Mark G0 complete only after the reviewed foundation and hosted jobs pass; otherwise G0 remains open and Stage 1 does not start.
