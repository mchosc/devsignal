# DevSignal G2 Offline Command Centre Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver `build --demo`, `check`, and a real local browser preview backed only by labeled synthetic data, with deterministic README, SVG, manifest, and snapshot bytes.

**Architecture:** Core validates bundled fixtures, selects and orders projects, and computes typed metrics. Render turns them into a fixed set of escaped, self-contained assets without I/O. CLI writes only an empty staging tree and validates it before reporting an HTML preview path.

**Tech Stack:** Existing pinned Rust 1.99.1 and G1 workspace; `quick-xml` 0.42.0 (no optional features), `sha2` 0.11.2 (default features off), `unicode-segmentation` 1.13.3, and existing Serde and tempfile. Browser/`rsvg-convert` are verification tools, not runtime dependencies.

---

Scope: [approved G2 design](<../specs/2026-11-28-devsignal-offline-demo-design.md#L16-L25>), DS-BOOT-03 through DS-BOOT-05 and the offline parts of DS-001, DS-004–DS-008 plus the optional fixture calendar. G1 is verified and remains uncommitted on `main`. Preserve that work; confirm where to execute G2 before writes. Do not stage, commit, push, contact GitHub APIs, read tokens, or touch `mchosc/mchosc`. No live fetch/export, static portfolio site, custom theme, animation, server, or remote widget.

## File map

| Owned paths | Purpose |
| --- | --- |
| `fixtures/{minimal,rich,adversarial}/snapshot.json`, `fixtures/rich/{devsignal.toml,calendar.json}` | Fixed reference time and synthetic cases; rich is default demo |
| `crates/devsignal-core/src/{lib,domain,demo,metrics}.rs`, `crates/devsignal-core/tests/demo.rs` | Fixture load and public-safe selection, UTC metric evaluation and calendar validation |
| `Cargo.toml`, `Cargo.lock`, `crates/devsignal-render/Cargo.toml`, `crates/devsignal-cli/Cargo.toml` | Reviewed lock changes and only the core/render/CLI edges actually used |
| `crates/devsignal-render/src/{lib,theme,svg,markdown,html,manifest}.rs`, `crates/devsignal-render/src/{modules.rs,svg/panels.rs}` | Typed module views, pure graphics/text/HTML, content hashes and safe SVG validation |
| `crates/devsignal-render/tests/{demo,svg}.rs` | Layout, escaping, format validation and stable bytes |
| `crates/devsignal-cli/src/{main,commands,demo,files}.rs`, `crates/devsignal-cli/tests/{demo,bootstrap}.rs` | CLI and guarded staging operations; update capability reporting and its Stage 1 test |
| `README.md`, `docs/quickstart.md`, `docs/metrics.md`, `docs/configuration.md` | Copy-paste-safe demo quickstart, verification, provenance and limitations |

## Task 1 — Fixture data, selection, and metrics

- [x] **Write red tests.** Core API: `demo::load_demo(case: DemoCase) -> Result<DemoData, DemoError>`, with `DemoCase::{Minimal, Rich, Adversarial}`. `DemoData` owns a validated `Config`, normalized `Snapshot`, selected display order, measured metrics, and optional `DemoCalendar`. Case flags are internal tests: CLI always uses `Rich`. `DemoData::selected()` is the post-filter project slice; `displayed()` iterates the capped leading slice. `config_source() -> &str` returns the exact bundled TOML bytes for manifest hashing (each case has a fixed source; no local config read). Metric view fields cover selected count, represented orgs, recently pushed repos, stars, and language coverage. `demo.calendar` is separate from the provider metric, which remains disabled. First get red against a compiling load shell, then implement.

  ```rust
  #[test]
  fn rich_demo_keeps_metrics_scope_larger_than_the_display() {
      use devsignal_core::demo::{DemoCase, load_demo};
      let demo = load_demo(DemoCase::Rich).unwrap();
      assert!(demo.snapshot.scope.demo);
      assert_eq!(demo.selected().len(), 12);
      assert_eq!(demo.displayed().count(), 8);
      assert_eq!(demo.snapshot.organizations.len(), 3);
      assert!(demo.calendar.is_some());
  }
  ```

  Run `cargo test -p devsignal-core --test demo --locked --offline`. Additional tests: two case-insensitive duplicate IDs or canonical names cannot inflate metrics; exclusion, fork, archive and self-profile deny before calculation; featured `order` then canonical name; rest pushed descending with missing last; recent includes both configured UTC interval boundaries and excludes a future timestamp; a missing count differs from real `0`.

- [x] **Load fixture files through G1 parsers.** Use `include_str!("../../../fixtures/rich/snapshot.json")` from `crates/devsignal-core/src/demo.rs` (and corresponding paths for the other inputs). Rich fixture: synthetic `demo-devsignal` identity, fictional orgs `devsignal-fixture-orbit`, `devsignal-fixture-foundry`, `devsignal-fixture-lab`, four named synthetic repositories per org (unique `fixture:` IDs), GitHub-shaped canonical URLs, and mixed languages/stars/forks/timestamps, including a missing language map, an empty map and genuine zeros. Fixed `as_of` is `2026-11-01T00:00:00Z`; no host time. Specify names/labels/headline, bio/philosophy, synthetic curated technology and research explicitly in rich config, with all 12 repos explicit, both variants, 8 display cap, and a few featured entries. Minimal snapshot is identity only; adversarial snapshot includes normal-length Unicode/RTL/emoji, punctuation and markup-like descriptions, not invalid/deliberately oversized wire objects. Keep boundary-rejection cases in tests. Every fixture label, config, and README must distinguish synthetic links from verified projects. Do not obtain live data to create any fixture.

- [x] **Implement selection and math.** `RepositoryId` compares immutable fixture IDs; add a borrowed string accessor used for deduplication. Add `UtcTimestamp::as_datetime(&self) -> time::OffsetDateTime` for calculations. Normalize case-insensitive owner/repo membership once and apply deny policies before deduplication. Drop exact duplicate records and reject conflicting duplicate IDs or canonical names; never choose based on input order. Recompute `snapshot.metrics.selected_repositories` from accepted projects. Count represented organizations once from verified synthetic org records; compute stars and recent pushes over all selected repos with checked sums and explicit partial coverage when some source fields are missing, unavailable when all are missing. Use curated names/relationships only; never infer affiliation. Add `metrics::language_mix` using checked `u128` sums; sort descending bytes then ascending Unicode label. Return measured/selected repository coverage and distinguish all-empty/zero from partial/missing. Round tenths of a percent by largest remainder to 1,000 units: compute floor and remainders on the full denominator, allocate remaining units by remainder descending/name ascending, and include the overflow bucket as `Other languages` or an explicit omitted share. Exact bytes remain in the snapshot. Test `{Rust: 600, TypeScript: 400}` plus `{Rust: 200, Python: 800}` → Rust 40%, Python 40%, TypeScript 20%, alphabetical ties and no renormalization when omitting lower ranks.

- [x] **Validate fixture-only activity.** Calendar JSON is bounded: `from`, `to`, and unique sorted `{date,count}` entries, with a fixed UTC duration up to 365 days and no values outside the window. Use UTC `time::Date` parsing and explicit week offsets; differentiate no bucket from zero. Include a leap-day and partial-week test; rich data can use the 12 weeks ending at the fixed reference date. No GitHub calendar semantics or restricted fields are invented. Keep the contribution collection flag off in the strict demo config; this separate synthetic visualization does not enable a provider. Run focused core tests green and check stable values after permuting input fixture order. Keep changes uncommitted.

## Task 2 — Typed rendering and asset validation

- [x] **Prepare required dependencies.** In `[workspace.dependencies]`, use `quick-xml = { version = "0.42.0", default-features = false }`, `sha2 = { version = "0.11.2", default-features = false }`, `unicode-segmentation = "1.13.3"`. Render inherits all three, existing serde/serde_json, and `devsignal-core` by path. CLI inherits render by path in Task 3. Check [quick-xml writer and reader](https://docs.rs/quick-xml/0.42.0/quick_xml/) and [sha2 digest API](https://docs.rs/sha2/0.11.2/sha2/). Dependency updates must resolve with Rust 1.99.1, registry sources and compatible licenses; run `cargo fetch --locked` after lock resolution. Keep existing CI's locked fetch and offline checks. No HTTP, HTML runtime, font, or template engine dependency.

- [x] **Write red render tests and implement typed presentation.** API: `devsignal_render::render_demo(&DemoData) -> Result<ArtifactSet, RenderError>`. `ArtifactSet` exposes `files() -> &BTreeMap<String, Vec<u8>>`, keyed by fixed relative paths. Access layout/escapers through render types only; domain data does not cross into markup unescaped. `modules.rs` makes typed sections for identity, project cards, organization groupings, technology, telemetry, research, and optional synthetic calendar. Shared models feed Markdown and preview HTML; never render arbitrary Markdown as HTML. Expected files: `README.md`, `snapshot.json`, `preview/index.html`, `assets/devsignal/manifest.json`, and paired SVGs for the rich modules `banner`, `project-radar`, `organizations`, `technology`, `telemetry`, `contributions`. The last is present only with a calendar. Disabled and empty models have meaningful Markdown states; omitted graphics are omitted from embedding and manifest. Use scope labels such as “selected public fixture repositories,” “repository push dates, not personal contributions,” and “synthetic calendar, not GitHub activity.” Avoid links claiming real synthetic projects exist.

  ```rust
  #[test]
  fn rich_output_is_stable_and_contains_both_banner_assets() {
      use devsignal_core::demo::{DemoCase, load_demo};
      use devsignal_render::render_demo;
      let demo = load_demo(DemoCase::Rich).unwrap();
      let a = render_demo(&demo).unwrap();
      assert_eq!(a.files(), render_demo(&demo).unwrap().files());
      for path in ["README.md", "preview/index.html", "assets/devsignal/banner-light.svg", "assets/devsignal/banner-dark.svg", "assets/devsignal/manifest.json"] {
          assert!(a.files().contains_key(path), "missing {path}");
      }
      assert!(std::str::from_utf8(&a.files()["README.md"]).unwrap().contains("Synthetic demo"));
  }
  ```

  Also assert a text-only project view, missing/empty metric states, no user information in fixture output, escaping of punctuation/HTML/link syntax, and that all generated asset references resolve. Run `cargo test -p devsignal-render --locked --offline` red first (compiling stub if necessary), then green after rendering.

- [x] **Implement Command Centre SVG primitives and safe reader.** Use `quick_xml::Writer` and `BytesText::new` for text. Fixed root `viewBox` with finite bounded dimensions; static SVG throughout. Allow `svg`, `title`, `desc`, `g`, `rect`, `line`, `circle`, `text`, and only the attribute names needed for geometry, literal SVG namespace, approved theme colors, accessibility IDs, and system fonts. No `style`, `href`, URL-valued attributes, custom namespaces, scripts/events, comments with user content, processing instructions, DTD/entity declarations, external refs, or animation. Expose `validate_svg(bytes: &[u8]) -> Result<(), RenderError>` and fail unless complete single-root allowed XML with title/desc, checked attribute values/duplicate names, bounded geometry, accepted predefined entities and no outside-root text other than whitespace. Write positive round-trip and negative allowlist tests (`DOCTYPE`, external resources, `foreignObject`, event attributes, unknown element, unsafe attribute value, malformed nesting/unescaped text). Bound each SVG to 500 KiB and arguments to the documented layout. Prefer <150 KiB per SVG, <=1 MiB total SVGs and <=40 KiB README; hard overall artifact cap 2 MiB.

- [x] **Use the approved light/dark tokens and responsive layout.** Dark background/panel/text/secondary/accent: `#080E19/#101D2E/#EDF5FF/#B0C1D5/#63CFFF`; light: `#F5F8FC/#FFFFFF/#132238/#475569/#075985`. Assert WCAG AA contrast ≥4.5:1 for text color/background pairs with actual swatches and relative luminance. Use restrained 960-wide logical panels (banner 250 high; radar adapts in two columns; orgs/technology/telemetry use compact rows; calendar uses weekly grid), predictable spacing and safe grapheme truncation. Use a concise image alt and SVG title/desc; text fallback keeps all essential detail readable at 320 px. Do not draw fake metrics when data is unavailable. Markdown text context: escape HTML, Markdown metacharacters and hidden wrap/injection, neutralize mentions/autolinks, and use only validated canonical links for clickable project text. HTML context: escape `& < > \" '` per context, use fixed CSS and paired local `<picture>` assets, no scripts, external resources or remote fonts. `preview/index.html` uses `../assets/devsignal/…`, README `./assets/devsignal/…`. Use real headings and links, not only SVG content. Keep markup documented and test both light/dark asset references.

- [x] **Build deterministic manifest last in memory.** `Manifest { schema_version, engine_version, demo, config_sha256, files }`, where each entry has exact relative path, `size_bytes`, and lowercase `sha256`. Use sorted paths and `sha2::Sha256::digest`. Content fingerprint follows the stable file list/digests; if exposed as a separate field, hash its canonical serialization. Bind to the bundled demo TOML (not local timestamps). Include all emitted files except the manifest itself; no absolute path, credentials, diagnostic bodies or wall-clock build time. App-level `check` will regenerate and byte-compare against this plan, so a hand-edited manifest cannot bless a modified HTML/SVG. Test staged JSON scope `demo=true`, manifest excludes itself and digest/size correctness. Serialize canonical stable JSON with final newline. Run render tests and verify no path creation from the library.

## Task 3 — Safe local CLI staging, validation and preview

- [x] **Write red process tests against G1 CLI.** Use `tempfile`, `env_clear` and the built binary, as in [G1 command tests](<../../../crates/devsignal-cli/tests/commands.rs>). Test fixture build twice, `check`, rejected replacement, and read-only preview exactly on the validated root:

  ```rust
  let args = ["build", "--demo", "--theme", "command-centre", "--out", ".devsignal/demo-a"];
  assert!(cli(dir.path(), &args).status.success());
  assert!(cli(dir.path(), &["check", "--input", ".devsignal/demo-a"]).status.success());
  assert_ne!(cli(dir.path(), &args).status.code(), Some(0));
  ```

  Also compare every byte of `demo-a` and `demo-b`; assert original files unchanged after refused rebuild; corrupt SVG, manifest or HTML, and reject `check`/`preview` with no writes. Reject extra unexpected file, symlink staging/asset file/components (Unix), traversal/equality with protected output and nonempty target. Test blank pre-existing output directory success. Run `cargo test -p devsignal-cli --test demo --locked --offline`, require red with unsupported `build`, not compilation failure.

- [x] **Add commands and implement the exact staging contract.** `Build { demo: bool, theme: String, out: PathBuf }`, `Check { input: PathBuf }`, `Preview { input: PathBuf }`. Accept only `build --demo --theme command-centre --out .devsignal/<name>` (theme defaults to `command-centre`). No snapshot build or export. All three use the same clean single-segment subdirectory of `.devsignal` relative to the invocation folder. Reject absolute inputs, traversal, malformed names, known protected fields, symlinks, or incorrect file kinds with safe errors. Use `safe_output_path` on the segment and fixed internal layout only; don't feed `.devsignal` through the G1 protected-output check. Support a missing target or empty existing directory for build; never delete or replace a pre-existing nonempty tree. Generate and validate in memory first. Check each actual filesystem component with symlink metadata and recheck before creating/opening; exclusively create each file, write manifest last. Do not follow links or write a `README.md` outside the staging tree. A failed mid-write can leave an incomplete local tree that fails check; use a fresh folder rather than deleting user files. No claim of race-proof publishing. `--config` is not consumed by these synthetic commands (document this); no live inputs are read or logged.

- [x] **Validate read-only and preview only trusted output.** Regenerate expected bytes from the same fixed rich fixture and theme; enumerate only directories present in the expected plan, rejecting unexpected children before recursion. Do not follow symlinks; verify exact safe file names, regular-file types and limits. For each file check exact length before bounded read and constant fixture output equivalence, including manifest digests. This intentionally accepts only this engine's deterministic demo bundles, not arbitrary author-provided manifests. `preview` uses the same validation then prints the absolute `preview/index.html` path, with no automatic launch, writes or service. Unsafe/invalid usage exit 2, rejected/damaged artifacts or render error exit 6, ordinary writes failure exit 7 (stable redacted diagnostics). Keep G1 commands, statuses, redaction, and read-only guarantees. Run process tests and all prior tests offline.

## Task 4 — Local acceptance and documentation

- [x] **Update README and quickstart.** Remove the statement that demo generation is unavailable. Retain the G1 config flow. Add the commands below (avoid `#` comment lines in interactive-paste blocks). Explain the directory must be fresh/empty, the default fixture does not contain the user's activity, and no publishing or remote profile support exists. Explain selected-versus-displayed/available/partial/zero, language rounding and synthetic calendar in `docs/metrics.md`.

  ```sh
  cargo build --release --locked --offline -p devsignal-cli
  bin="$PWD/target/release/devsignal"
  "$bin" build --demo --theme command-centre --out .devsignal/demo-a &&
  "$bin" check --input .devsignal/demo-a &&
  "$bin" preview --input .devsignal/demo-a
  ```

- [x] **Verify all gates after review.** Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked --offline -- -D warnings`, `cargo test --workspace --locked --offline`, and `cargo build --workspace --release --locked --offline`. Run the three command quickstart with cleared environment, repeat into another fresh staging name, and compare `diff -r` between outputs. Confirm asset size bounds, manifest unchanged, valid SVG, no remote resource references in SVG or HTML (the literal SVG namespace and validated textual project anchors are not fetched assets), no known privacy sentinel leakage, and no consumer repo mutation. Use the installed Chrome or Safari to inspect `preview/index.html` at desktop and ~320 px light/dark, including text with images disabled. If available, use `rsvg-convert` to rasterize both variants as an independent check. Capture local screenshot(s) under ignored `.devsignal/` when available. Describe any environment limitations rather than claiming a visual check that was not made. Audit updated lock with the pinned tool if available; report if awaiting separately authorized CI. Final integration review must confirm G1 still passes and no live network/write paths exist. Do not mark G2 complete until the actual preview opens and both deterministic builds pass. Leave code and output local, uncommitted and unpublished.

## Local verification

Rust 1.99.1 on macOS ARM64: fmt, locked offline Clippy, 79 workspace tests, the release build, and locked resolution passed. Two synthetic builds matched byte-for-byte. All 12 SVGs rasterized independently; largest SVG 9,713 bytes, combined SVGs 48,944 bytes. A local Chrome `file:` preview loaded both themes at 1,180 and 320 CSS pixels without horizontal overflow, and the 320-pixel view retained text and scope labels with images blocked. The preview issued no HTTP(S) resource requests in this check. No hosted G1/G2 CI, RustSec audit, Safari, or GitHub profile rendering verification was performed for these changes. Nothing staged, committed or pushed.
