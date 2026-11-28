# DevSignal G1 Configuration and CLI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver DS-BOOT-02 and the G1 CLI foundation: a credential-free, offline `init → validate → config schema` workflow on a typed version-1 config and snapshot contract.

**Architecture:** Core separates config deserialization from semantic validation, and snapshot wire data from any live visibility proof. Only the CLI touches the filesystem; it passes parsed data to core and maps typed failures to stable, sanitized diagnostics. Neither adapter nor renderer is used here; G2 gets a separate implementation plan after G1 is verified.

**Tech Stack:** Pinned workspace Rust 1.99.1; Clap derive, Serde, TOML, Schemars, URL, time, and tempfile (tests and the developer-only schema generator).

---

Use the [approved offline design](<../specs/2026-11-28-devsignal-offline-demo-design.md>) and product brief §§5, 7, 10, 14 (Stage 1). G0 was verified on [`17a32e4`](https://github.com/mchosc/devsignal/actions/runs/46158163953). Only use the `mchosc/devsignal` engine checkout. The maintainer explicitly selected the existing `main` checkout for local G1 implementation. Do not create a worktree; preserve the current uncommitted design and this plan. Do not stage, commit, push, touch `mchosc/mchosc`, or change repository settings under the implementation approval alone.

## File map

| Path | Responsibility |
| --- | --- |
| `Cargo.toml`, `Cargo.lock`, `crates/devsignal-core/Cargo.toml`, `crates/devsignal-cli/Cargo.toml` | Reviewed, locked dependencies; CLI depends on core; no other new workspace dependency edges |
| `crates/devsignal-core/src/lib.rs`, `config.rs`, `config/validate.rs` | Public core modules, versioned TOML structs, explicit defaults, and pure semantic checks |
| `crates/devsignal-core/src/domain.rs`, `snapshot.rs`, `schema.rs` | Validated values, versioned wire types with no live trust, schema generation |
| `crates/devsignal-core/tests/config.rs`, `snapshot.rs`, `schemas.rs` | Config, round-trip, and schema contract tests |
| `crates/devsignal-core/examples/write_schemas.rs`, `schemas/config-v1.schema.json`, `schemas/snapshot-v1.schema.json` | Explicit offline schema regeneration and reviewed examples of generated contracts |
| `crates/devsignal-cli/src/main.rs`, `commands.rs`, `files.rs` | Clap entry, command handling, bounded safe local file operations |
| `crates/devsignal-cli/assets/starter.toml`, `crates/devsignal-cli/assets/README.template.md` | Fixtures embedded with `include_str!` for `init` |
| `crates/devsignal-cli/tests/bootstrap.rs`, `crates/devsignal-cli/tests/commands.rs` | Retire obsolete bootstrap expectations; verify real executable in temp folders |
| `examples/minimal/devsignal.toml`, `examples/minimal/profile/README.template.md`, `docs/configuration.md`, `README.md`, `.github/workflows/ci.yml` | Runnable example, contract documentation and offline CI after dependency fetch |

Short paths within each row are relative to the parent of the first path.

### Task 1: Establish the config and dependency baseline

- [x] **Inspect and pin only needed direct dependencies.** The [current crate registry](https://crates.io/) returned these non-yanked versions, all with an advertised MSRV at or below the pinned toolchain. Add to the root manifest and inherit only the listed dependencies from each crate's manifest. Add the CLI-to-core path dependency in the CLI's `[dependencies]`. Starting once with network, run `cargo generate-lockfile`, `cargo fetch --locked`, and `cargo tree --workspace --locked --offline -e features`. Review registry-only third-party sources, feature graph and licenses before proceeding; stop on an unexpected source, incompatible license or advisory. Do not add HTTP, async, templating or test HTTP dependencies.

  ```toml
  [workspace.dependencies]
  clap = { version = "4.6.10", default-features = false, features = ["derive", "std", "help", "usage", "error-context"] }
  schemars = "1.2.3"
  serde = { version = "1.0.229", features = ["derive"] }
  serde_json = "1.0.154"
  time = { version = "0.3.55", default-features = false, features = ["std", "formatting", "parsing"] }
  toml = { version = "1.2.3", default-features = false, features = ["std", "parse", "serde"] }
  url = "2.5.9"
  tempfile = "3.27.0"
  ```

  Core inherits `schemars`, `serde`, `serde_json`, `time`, `toml`, and `url`. It also inherits `caseless = "0.2.2"` for canonical Unicode path comparisons, which avoid missed aliases on case-insensitive or normalization-insensitive volumes. Compare components with `caseless::canonical_caseless_match_str`, including protected segment checks, and reuse those checks in the CLI instead of defining a second path policy. Reject Unicode default-ignorable characters, which some filesystem lookups discard. Use the existing locked `icu_properties = { version = "2.4.0", default-features = false, features = ["compiled_data"] }` as a core direct dependency for this property rather than hand-maintaining a character list. CLI inherits `clap` and `serde_json` and uses `devsignal-core = { path = "../devsignal-core" }`; use `tempfile` only as a dev-dependency in CLI process tests and core's schema-generator example and tests. No `default-features` override in members. Keep the lockfile reviewable. Update the CI workspace job right after toolchain install, before any offline Cargo commands:

  ```yaml
      - name: Fetch locked dependencies
        run: cargo fetch --locked
  ```

  Leave all check commands `--locked --offline` and the separate read-only audit intact. This matters on a fresh hosted runner: dependencies are now needed, although test bodies do not access the network. For local work, set `PATH="$HOME/.cargo/bin:$PATH"` per shell, not in the user's shell startup files.

- [x] **Add the red config tests** in `crates/devsignal-core/tests/config.rs`. These establish the public entry point `Config::parse` and stable rules. For initial red, an empty shell for the entry point may return `ConfigError::InvalidToml { line: None }` until green; do not mistake compile errors for red behavior evidence.

  ```rust
  use devsignal_core::config::{Config, ConfigError};

  const MINIMAL: &str = "schema_version = 1\n[profile]\nusername = 'example'\n";

  fn invalid_field(input: &str, field: &'static str) {
      assert!(matches!(Config::parse(input), Err(ConfigError::Field { field: actual, .. }) if actual == field), "expected {field}");
  }

  #[test]
  fn minimal_config_is_strict_and_collects_no_calendar() {
      let cfg = Config::parse(MINIMAL).unwrap();
      assert_eq!(cfg.profile.username, "example");
      assert!(cfg.projects.include.is_empty());
      assert!(!cfg.metrics.include_contribution_calendar);
  }

  #[test]
  fn invalid_configuration_is_rejected() {
      assert!(matches!(Config::parse(&MINIMAL.replace("= 1", "= 2")), Err(ConfigError::UnsupportedVersion)));
      assert!(matches!(Config::parse(&format!("{MINIMAL}token = 'DS_TEST_SECRET'\n")), Err(ConfigError::InvalidToml { .. })));
      invalid_field(&format!("{MINIMAL}\n[projects]\ninclude = ['Example/tool', 'example/TOOL']"), "projects.include");
      invalid_field(&format!("{MINIMAL}\n[metrics]\nwindow_days = 0"), "metrics.window_days");
      invalid_field(&format!("{MINIMAL}\n[output]\nmanaged_assets = '../out'"), "output.managed_assets");
      invalid_field(&format!("{MINIMAL}links = [{{label = 'bad', url = 'https://127.0.0.1/'}}]"), "profile.links");
      invalid_field(&format!("{MINIMAL}\n[metrics]\ninclude_contribution_calendar = true\n[modules]\ncontributions = true"), "metrics.include_contribution_calendar");
  }
  ```

  Run `cargo test -p devsignal-core --test config --locked --offline`; verify failure because validation is not present before replacing the shell.

- [x] **Implement typed parsing and cross-field checks.** Use the following root and apply `#[serde(deny_unknown_fields)]` and `JsonSchema` to every nested struct; `#[serde(default)]` at the field or section level must reflect the explicit contract, not unreviewed zero/false derives. Keep parse and semantic validation separate in core. No filesystem or I/O dependency.

  ```rust
  #[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
  #[serde(deny_unknown_fields)]
  pub struct Config {
      pub schema_version: u32,
      pub profile: Profile,
      #[serde(default)] pub provider: Provider,
      #[serde(default)] pub organizations: Organizations,
      #[serde(default)] pub projects: Projects,
      #[serde(default)] pub technology: Technology,
      #[serde(default)] pub privacy: Privacy,
      #[serde(default)] pub metrics: MetricsConfig,
      #[serde(default)] pub modules: Modules,
      #[serde(default)] pub theme: Theme,
      #[serde(default)] pub research: Research,
      #[serde(default)] pub output: Output,
  }

  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub enum ConfigError {
      InvalidToml { line: Option<usize> },
      UnsupportedVersion,
      Field { field: &'static str, rule: &'static str },
  }
  ```

  Field/enum contract, in addition to the product brief's table:

  | Section | Required keys, defaults and checks |
  | --- | --- |
  | `profile` | Required `username: String`; `display_name`, `headline`, `bio`, `philosophy` optional strings; `locale = "en"`; `links = []` containing `{label, url}`. Login 1–39 ASCII alphanumeric or internal single hyphens. 10 links maximum; fields are bounded by Unicode character count: name 80, headline 160, bio 600, philosophy 300, label 80, locale 32, URL 2048. Reject empty required strings and controls other than editorial line breaks in bio/philosophy. |
  | `provider` | `kind = "github"`; request timeout 20 (1–60), max requests 160 (1–1000), pages 10 (1–100), retries 3 (0–5), retry seconds 120 (1–300). Sizes are unsigned integers; no arbitrary host or token fields. |
  | `organizations` | `include = []`, `fetch_metadata = true`; limit 20 unique case-insensitive valid logins. |
  | `projects` | `selection = "explicit"` (`explicit`, `discover`); `include`, `exclude`, `featured` empty; `exclude_forks`, `exclude_archived`, `exclude_profile_repository` true; `max_selected = 20` (1–100), `max_displayed = 8` (1–`max_selected`). Include/exclude cap 100 and validate each `owner/repo`; include cannot exceed max selected. Featured entries must reference include, never exclude; reject duplicate featured entries. Exclusions take precedence for non-featured overlap. Roles/lifecycle use the brief's enums; order optional defaults 0, label 80, description 300, at most 12 tags of up to 40 chars. |
  | `technology` | `curated = []` (at most 32 items, 80 chars each); `max_languages = 8` (1–20); `include_other = true`. |
  | `privacy` | `mode = "strict_public"` (`strict_public`, `public_profile_aggregate`); all three optional booleans default false. Reject `allow_custom_theme_paths = true` in bundled-only G1. No credentials are loaded in either mode by validation. |
  | `metrics` | `window_days = 365` (1–365); `include_language_bytes` and `include_project_counts` true; `include_contribution_calendar` and `include_releases` false. Calendar requires aggregate opt-in and both contributions switches; reject strict calendar before module ordering. Releases are a known future field; reject mismatched timeline/releases switches. |
  | `modules` | Identity/projects/organizations/technology/telemetry true; contributions/constellation/timeline/research false. `order` defaults to identity, projects, organizations, technology, telemetry, contributions, constellation, timeline, research. Accept disabled entries without repeating them; every enabled module must occur exactly once. |
  | `theme` | `name = "command-centre"`; `variant = "both"` (`light`, `dark`, `both`); `accent` optional six-digit `#RRGGBB`; `reduced_motion = true`. G2 derives accessible contrast tokens before rendering; no assumption an override is directly readable. |
  | `research` | `entries = []`; limit 12, title 100, summary 300, status exploring/building/published/paused, optional approved HTTPS URL. |
  | `output` | `readme`, `svg`, `json` true; `website` false; `profile_template = "profile/README.template.md"`, `managed_assets = "assets/devsignal"`. Reject empty, absolute, leading/trailing or repeated slash, `.`/`..`, backslashes, colons, controls, and leading/trailing whitespace within any segment; forbid paths entering `.git` or `.devsignal` as a segment, case-insensitively. The template and managed output cannot equal or be an ancestor/descendant of each other or `README.md` (component-aware, case-insensitive). CLI also rejects overlaps involving the selected config path. |

  `Config::parse(&str) -> Result<Self, ConfigError>` deserializes, checks `schema_version == 1`, and calls `validate`; copy only the line number derived from `toml::de::Error::span()` if available. Define `Display` with static field and rule strings; never report the original deserialization diagnostic or user values. Bound the text read in the CLI before invoking `parse`. Use `HashSet`/`BTreeSet` of ASCII lowercase identifiers for duplicates. Repository `owner/repo` syntax: one slash, validated login, repo of 1–100 ASCII letters, digits, `.`, `_`, `-`; forbid `.` and `..`. Parse HTTPS URLs with `url::Url`; reject whitespace/controls before parsing, credentials, any fragment (conservative v1 policy), literal IP hosts, single-label hosts, and localhost/LAN suffixes `.localhost`, `.local`, `.internal`, `.test`, or `.invalid`. This is a syntactic policy, not a DNS guarantee; no link is used as a request destination. Define the reusable checks in `domain.rs` now (`pub fn valid_login(value: &str) -> bool` shared with CLI initialization, `pub(crate) fn valid_repo_name(value: &str) -> bool`, and `pub(crate) fn parse_https_url(value: &str) -> Option<url::Url>`). Config calls those checks; Task 2 reuses them rather than copying the rules. Re-run the config tests green and add matrix cases for each semantic field, including all four legal featured lifecycle labels plus `unspecified`, a valid multi-org config, and deny-vs-include behavior.

### Task 2: Implement snapshot wire types and synchronized schemas

- [x] **Create red contract cases in `crates/devsignal-core/tests/snapshot.rs`.** Use this minimum fixture for G1 only (not the rich G2 fixture). `Snapshot::parse_json` returns a typed value; `serde_json::to_value` must preserve the public shape on round-trip, and decode cannot produce visibility proof. Test malformed root version, timestamps, paths/URLs, unknown fields, and fixture/live-provenance mismatch. A shell returns error first for the positive case.

  ```rust
  use devsignal_core::snapshot::Snapshot;

  const FIXTURE: &str = r#"{
    "schema_version":1,"provider":"fixture","as_of":"2026-11-01T00:00:00Z",
    "subject":{"username":"example","display_name":"Example Developer"},
    "scope":{"privacy_mode":"strict_public","selection":"explicit","demo":true},
    "projects":[],"organizations":[],
    "metrics":{"selected_repositories":{"status":"available","value":0,"source":"selected_projects","unit":"repositories"}},
    "quality":{"complete":true,"warnings":[]}
  }"#;

  #[test]
  fn snapshot_round_trips_a_real_zero() {
      let snapshot = Snapshot::parse_json(FIXTURE).unwrap();
      assert_eq!(serde_json::to_value(snapshot).unwrap(), serde_json::from_str::<serde_json::Value>(FIXTURE).unwrap());
  }

  #[test]
  fn rejects_unknown_versions_and_unverified_live_provenance() {
      for text in [
          FIXTURE.replace("\"schema_version\":1", "\"schema_version\":2"),
          FIXTURE.replace("\"demo\":true", "\"demo\":false"),
          FIXTURE.replace("\"provider\":\"fixture\"", "\"provider\":\"github\""),
          FIXTURE.replace("2026-11-01T00:00:00Z", "not-a-date"),
      ] {
          assert!(Snapshot::parse_json(&text).is_err());
      }
  }
  ```

  Run `cargo test -p devsignal-core --test snapshot --locked --offline`; require the positive red assertion before domain logic.

- [x] **Implement the value and wire contract.** Keep wrapper fields private. For `RepositoryId`, `HttpsUrl`, and `UtcTimestamp`, use checked `TryFrom<String>` for Serde input and `#[schemars(with = "String")]`. Serialize the ID and URL via `From<Self> for String`; serialize the timestamp with a fallible RFC 3339 formatter so an unexpected formatting failure is an error rather than a panic. Represent repository IDs as `fixture:<bounded opaque id>` (1–100 ASCII alphanumeric, dot, underscore, hyphen); no namespace for live authorization in G1. Validate canonical project full names separately. Use `time::OffsetDateTime::parse` with `Rfc3339`, store UTC, require canonical UTC `...Z` on the wire, and serialize using `Rfc3339` to the same wire type. Use the URL policy in Task 1 and reuse normalized URL wrappers in wire structures. In schema generation, explicitly use JSON Schema 2020-12 from [Schemars](https://docs.rs/schemars/1.2.3/schemars/); structural constraints are not proof of semantic validity.

  Wire API (no public record that carries live evidence):

  ```rust
  #[derive(Debug, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
  #[serde(rename_all = "snake_case", tag = "status", deny_unknown_fields)]
  pub enum Availability<T> {
      Available { value: T },
      Partial { value: T, reason: CompletenessReason },
      Unavailable { reason: UnavailableReason },
      Disabled,
  }

  #[derive(Debug, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
  #[serde(deny_unknown_fields)]
  pub struct Snapshot {
      pub schema_version: u32,
      pub provider: SnapshotProvider,
      pub as_of: UtcTimestamp,
      pub subject: PublicIdentity,
      pub scope: CollectionScope,
      pub projects: Vec<PublicProject>,
      pub organizations: Vec<PublicOrganization>,
      pub metrics: Metrics,
      pub quality: DataQuality,
  }
  ```

  Use a single-variant `SnapshotProvider::Fixture` and `ProjectVisibility::PublicFixture`; either renders only a demo. `PublicIdentity` has username and display name. `PublicProject` contains fixture repo ID, full name, canonical HTTPS URL, optional description, optional primary language/language bytes/stars/forks/push timestamp, archived/fork flags, lifecycle and optional curated role. `PublicOrganization` has fixture ID, login and HTTPS URL. `CollectionScope` has privacy mode, selection and required `demo = true`; no aggregate mode proof. `DataQuality` has `complete` and bounded typed warning codes; warnings are not arbitrary remote text. `Metrics` has `selected_repositories: RepositoryCountMetric` and an optional, disabled-only `profile_contributions` field, omitted when absent. To preserve the flat sample without combining Serde's incompatible `flatten` and `deny_unknown_fields`, use an internally tagged `RepositoryCountMetric`: `Available { value: u64, source: CountSource, unit: CountUnit }`, `Partial { value: u64, source: CountSource, unit: CountUnit, reason: CompletenessReason }`, `Unavailable { reason: UnavailableReason }`, or `Disabled`. `CountSource::SelectedProjects` and `CountUnit::Repositories` are single-variant, snake-case enums; the non-disabled provider-contribution statuses are out of scope. Use `Availability<T>` for generic normalized measurements. Preserve exact integer byte counts as `BTreeMap<String,u64>`. Reject inconsistent identity names, scope, provider, version and invalid value encodings in `Snapshot::parse_json` and do not add a constructor that makes decoded JSON a trusted live input. Tests should prove `public` is rejected as wire visibility and absent data is not coerced to zero. Re-run focused tests.

- [x] **Generate and test schemas.** Expose `schema::config_v1() -> schemars::Schema` and `schema::snapshot_v1() -> schemars::Schema`, generated from the same root types. Use explicit `schemars::generate::SchemaSettings::draft2020_12().into_generator().into_root_schema_for::<Config>()` and analog for `Snapshot`. `write_schemas` accepts one existing output directory argument, writes pretty JSON with final newline to exactly `config-v1.schema.json` and `snapshot-v1.schema.json`, and has no write by default with no arguments. Preflight both destinations before writing; reject symlinks and nonregular entries. Serialize both outputs before publishing them and atomically replace each regular file using a same-directory `tempfile::NamedTempFile`, so a hard link does not get truncated. Test both safe replacement and the no-write-on-preflight-failure behavior with example tests enabled in the core manifest. Tests compare JSON values not whitespace. Add the assertion before generating the schema files, with a useful error if absent, then generate and rerun.

  ```rust
  #[test]
  fn schemas_match_committed_values() {
      use devsignal_core::schema::{config_v1, snapshot_v1};
      use std::{fs, path::Path};
      let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
      for (filename, schema) in [("config-v1.schema.json", config_v1()), ("snapshot-v1.schema.json", snapshot_v1())] {
          let text = fs::read_to_string(root.join(filename)).expect("committed schema missing");
          let committed: serde_json::Value = serde_json::from_str(&text).unwrap();
          assert_eq!(committed, serde_json::to_value(schema).unwrap(), "schema drift: {filename}");
      }
  }
  ```

  Run `cargo test -p devsignal-core --test schemas --locked --offline`, expect missing before creation; run `cargo run -p devsignal-core --example write_schemas --locked --offline -- schemas`; run tests again. The starter and example must parse from TOML; document that generated JSON Schema describes TOML's value shape, while cross-field security policy stays authoritative in Rust. No renderer is added here.

### Task 3: Implement and test the offline CLI

- [x] **Write process tests first** in `crates/devsignal-cli/tests/commands.rs`, using `tempfile::TempDir` and clearing the environment on every child. Read the old `bootstrap.rs`; replace obsolete exact bootstrap message assertions with new version/usage/secret-redaction assertions rather than keeping behavioral tests for intentionally removed Stage 0 output. Baseline red: `init` is rejected as unavailable.

  ```rust
  use std::{fs, path::Path, process::{Command, Output}};

  fn cli(dir: &Path, args: &[&str]) -> Output {
      Command::new(env!("CARGO_BIN_EXE_devsignal"))
          .current_dir(dir).env_clear().args(args).output().unwrap()
  }

  #[test]
  fn init_validate_and_schema_work_in_a_clean_directory() {
      let dir = tempfile::tempdir().unwrap();
      let dir = dir.path();
      assert!(cli(dir, &["init", "--username", "example", "--theme", "command-centre"]).status.success());
      let path = dir.join("devsignal.toml");
      let before = fs::read(&path).unwrap();
      assert!(dir.join("profile/README.template.md").is_file());
      assert!(cli(dir, &["validate", "--config", "devsignal.toml"]).status.success());
      assert_eq!(before, fs::read(&path).unwrap());
      assert_eq!(cli(dir, &["init", "--username", "example"]).status.code(), Some(2));
      assert_eq!(before, fs::read(&path).unwrap());
      let schema = cli(dir, &["config", "schema"]);
      assert!(schema.status.success());
      assert!(serde_json::from_slice::<serde_json::Value>(&schema.stdout).unwrap().get("$schema").is_some());
  }

  #[test]
  fn invalid_config_does_not_echo_input_or_environment() {
      let dir = tempfile::tempdir().unwrap();
      fs::write(dir.path().join("devsignal.toml"), "token = 'DS_SYNTHETIC_SECRET'\n").unwrap();
      let out = cli(dir.path(), &["validate"]);
      assert_eq!(out.status.code(), Some(2));
      assert!(out.stdout.is_empty());
      assert!(!String::from_utf8_lossy(&out.stderr).contains("DS_SYNTHETIC_SECRET"));
  }
  ```

  Run `cargo test -p devsignal-cli --test commands --locked --offline`; prove red on `init`. Add one Unix `symlink` test against a generated profile directory and one collision test with an existing template and absent config; both must fail without writing into the symlink or replacing the template. Add a 128 KiB-plus-one config test, `--config` both positions, `--version`/`version`, `doctor`, and unavailable command cases.

- [x] **Wire only the offline commands.** Implement these Clap shapes in `main.rs` to establish the flags; `commands.rs` does dispatch, `files.rs` enforces exclusive write and bounded read. No handlers for live commands in Stage 1.

  ```rust
  #[derive(clap::Parser)]
  #[command(name = "devsignal", version)]
  struct Cli {
      #[arg(long, global = true, default_value = "devsignal.toml")]
      config: std::path::PathBuf,
      #[command(subcommand)]
      command: Command,
  }

  #[derive(clap::Subcommand)]
  enum Command {
      Init { #[arg(long)] username: String, #[arg(long, default_value = "command-centre")] theme: String },
      Validate,
      Config { #[command(subcommand)] command: ConfigCommand },
      Doctor,
      Version,
  }

  #[derive(clap::Subcommand)]
  enum ConfigCommand { Schema }
  ```

  Call `Cli::try_parse()`. For generated help/version, print trusted Clap material and return 0; all other parser errors get a static `DS_USAGE: invalid or unsupported command or option; see --help` to stderr and exit 2. For config errors return `DS_CONFIG` followed by core's safe display message; file policy errors `DS_PATH` with static action context and exit 2. Do not print raw paths or host environment values for errors. `version` and `--version` report `env!("CARGO_PKG_VERSION")`; `doctor` reports version and local-only capabilities without credentials, filesystem enumeration or network. `config schema` pretty-prints `config_v1()` plus newline to stdout; handle output I/O failures as exit 1, not silent success.

  `init`: validate the login/theme before substituting `__USERNAME__` (use `str::replacen` after ASCII login validation), then validate the resulting config before writes. Embedded TOML content:

  ```toml
  schema_version = 1
  [profile]
  username = "__USERNAME__"
  [projects]
  selection = "explicit"
  include = []
  [privacy]
  mode = "strict_public"
  [metrics]
  include_contribution_calendar = false
  [theme]
  name = "command-centre"
  [output]
  profile_template = "profile/README.template.md"
  managed_assets = "assets/devsignal"
  ```

  Embed a minimal Markdown template with one `{{ profile_sections }}` marker. `init` and `validate` use the selected config's existing parent as trusted root (`.` for a bare name), canonicalized once; forbid symlinks in the config file itself and in every component under that root for template/managed paths with `symlink_metadata`. A missing component is not a symlink; reject existing nonregular template/config files or nondirectory assets. For init, require `--config` to be a normal relative path within the current directory, with no symlinked or protected components (a leading `./` is rejected; use the bare name). Validate its path before canonicalizing the chosen parent, which must already exist. Preflight both destinations and all ancestors before writes, create needed profile dirs one component at a time with symlink rechecks, then open files with `OpenOptions::new().write(true).create_new(true)`. This is local initialization, not a production race-resistant exporter: never remove someone else's files on partial failure; report partial initialization if the second write fails. For validate, open a verified regular config and use `Read::take(128 * 1024 + 1)`; reject oversized/invalid UTF-8 input. Check configured output paths and overlaps, require configured existing template when README is enabled, and do not write. Do not parse arbitrary template contents in G1. Run focused process tests green, check CLI help and doctor without configuration, and verify diagnostic redaction and symlink tests.

### Task 4: Document and verify G1

- [x] **Add the checked-in example and docs.** Copy starter config/template, replacing `__USERNAME__` only with `example`, to the paths in the file map. No real personal data or selected repositories. Test the example through the actual `validate --config examples/minimal/devsignal.toml` path (CI process test run from the workspace root or via `CARGO_MANIFEST_DIR`). Explain explicit bounds/defaults and structural-vs-semantic schema checks in `docs/configuration.md`, plus what is unavailable. Update the README with verified G1 commands and note that an initial `cargo fetch --locked` prepares an offline build and that no demo is generated yet. Do not add a published excerpt about G2 or claim no third-party crates after Task 1.

- [x] **Re-run fresh verification from the engine root and smoke-test a clean consumer directory:**

  ```sh
  export PATH="$HOME/.cargo/bin:$PATH"
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets --locked --offline -- -D warnings
  cargo test --workspace --locked --offline
  cargo build --workspace --release --locked --offline
  cargo run --locked --offline -p devsignal-cli -- validate --config examples/minimal/devsignal.toml
  devsignal_bin="$PWD/target/release/devsignal"
  smoke_dir=$(mktemp -d)
  (cd "$smoke_dir" && "$devsignal_bin" init --username example && "$devsignal_bin" validate && "$devsignal_bin" config schema > config-schema.json)
  ```

  Expect zero failures, deterministic schemas and clean local `init`/`validate`. Run `cargo audit --file Cargo.lock` if the pinned audit tool is available; otherwise record the gap and require the read-only CI audit after separately authorized publication. Record exact commands and results. Review the complete changed and untracked paths, root dependency graph and allowed sources, documented defaults, no unsafe code or network calls in the commands, and no writes outside approved paths. G1 only passes after implementation review and verified offline checks; do not start renderer development before it. Leave changes uncommitted unless separately authorized.

## Local verification

Rust 1.99.1 on macOS ARM64: formatting, locked offline Clippy, all 63 workspace tests, the release build, and lockfile verification passed. The release binary validated the checked-in example, then initialized and validated a fresh folder with an empty environment; its emitted config schema matched the checked-in schema byte for byte. G1 changes are uncommitted. Hosted G1 checks and RustSec auditing have not run; `cargo-audit` was unavailable locally.
