# DevSignal Stage 0: engine bootstrap

**Scope:** DS-BOOT-01 / G0. This establishes the foundation for DS-001 and DS-008; it does not deliver either requirement. The first product milestone remains the offline Command Centre demo at G2.

## Repository and license

Use the existing `mchosc/devsignal` checkout as the engine repository. `DevSignal` remains a working name; name and registry clearance precede public distribution. Use the MIT license, attributed to `DevSignal contributors` (2026). Mark the Cargo packages as not for registry publication during bootstrap.

Keep engine and profile work separate. Do not modify `mchosc/mchosc`, change the remote or its settings, create a GitHub repository, commit, or push under this approval. Hosted CI verification requires a separately authorized way to run the workflow on GitHub.

## Workspace

Use a virtual Cargo workspace, Rust edition 2024, resolver 3, and pinned Rust 1.99.1 with rustfmt and Clippy. Include four crates with no third-party dependencies:

| Crate | Boundary |
| --- | --- |
| `devsignal-core` | Domain, configuration, privacy policy, and analytics; does not depend on GitHub, rendering, or CLI. |
| `devsignal-github` | GitHub adapter; may depend on core. |
| `devsignal-render` | Presentation and output validation; may depend on core. |
| `devsignal-cli` | Composition and local I/O; owns the `devsignal` executable. |

Add dependency edges only when used. Forbid unsafe code across the workspace. Generate a lockfile and include it in the changes for review. The initial executable may identify itself as a bootstrap, but must not present unimplemented commands as working. Do not add configuration, providers, rendering, credentials, or export behavior in this stage.

## Repository conventions and CI

- Document the current project state and local checks in `README.md`. Add `CONTRIBUTING.md` for engineering conventions, dependency and license review, and synthetic test data. Add `SECURITY.md` for reporting: use GitHub private vulnerability reporting if available, without claiming it has been enabled or inventing a contact. If no private channel is available, ask publicly only how to reach a maintainer privately, without disclosing the finding.
- Ignore Cargo build output, local DevSignal state, and common local secret files. Keep credentials and raw provider data out of source control and fixtures.
- Add six ADRs: CLI-first modular monolith; strict-public default and explicit aggregate opt-in; static self-contained outputs; separate engine and consumer repositories; explicit publication gate; no P0 database or runtime server.
- Add CI for pull requests and pushes to `main`, with repository contents read-only, no secrets and no persisted checkout credentials. Use verified full commit SHAs for GitHub Actions, install the pinned Rust toolchain, and run formatting, Clippy, offline workspace tests, and a RustSec dependency audit. The audit may use the network to update the advisory database; the test suite does not require it. Pin and verify the audit tool version before adding it to CI.

## Verification and gate

Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, and `cargo build --workspace --release --locked --offline` with the pinned toolchain. Verify the workspace builds `devsignal`, the lockfile is usable without dependency resolution changes, and the CI configuration only grants the intended permissions. Run the audit locally if tooling is available; report it as unverified otherwise.

G0 requires both a reviewed foundation and a successful hosted CI run. Local success does not substitute for hosted CI; if there is no authorized hosted run, stop and report that G0 is still open. Do not start Stage 1 while G0 is open.
