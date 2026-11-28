# Configuration v1

DevSignal reads UTF-8 TOML. Set `schema_version = 1` and supply `[profile]` with a `username`. Unknown keys are rejected, including in nested tables. All other sections and fields can be omitted unless noted below. `validate` checks these settings locally. The [offline demo](quickstart.md) uses its own bundled config. Neither it nor the separate [activity preview](activity.md) reads this profile config. Provider and privacy fields are validated but do not enable live profile generation, activity analysis, or publishing.

## Defaults and limits

Text limits count Unicode code points. Text fields reject control characters except that `bio` and `philosophy` allow newline. Where nonblank text is required, whitespace alone is not enough.

| Section | Defaults and constraints |
| --- | --- |
| `[profile]` | `username` is required: 1–39 ASCII letters, digits, or single internal hyphens. `display_name` (80 characters), `headline` (160), `bio` (600), and `philosophy` (300) are optional. `locale` defaults to `en` and must be nonblank, at most 32 characters. `links` defaults to `[]`, with up to 10 entries, each with a nonblank `label` of at most 80 characters and a display `url`. |
| `[provider]` | `kind = "github"` (only accepted value). `request_timeout_seconds = 20` (1–60), `max_requests_per_run = 160` (1–1000), `max_pages_per_listing = 10` (1–100), `max_retries = 3` (0–5), `max_total_retry_seconds = 120` (1–300). These settings do not initiate network requests or control the separate activity preview. |
| `[organizations]` | `include = []` (up to 20 logins with the same syntax as `username`, no case-insensitive duplicates); `fetch_metadata = true`. |
| `[projects]` | `selection = "explicit"` (also accepts `discover`); `include`, `exclude`, and `featured` default to `[]`. `max_selected = 20` (1–100), `max_displayed = 8` (1 through `max_selected`). `include` may have at most `max_selected` entries; `exclude` at most 100. `exclude_forks`, `exclude_archived`, and `exclude_profile_repository` default to `true`. See project rules below. |
| `[technology]` | `curated = []` (up to 32 nonblank strings of at most 80 characters each), `max_languages = 8` (1–20), `include_other = true`. |
| `[privacy]` | `mode = "strict_public"` (also accepts `public_profile_aggregate`). `include_public_snapshot`, `include_contact_email`, and `allow_custom_theme_paths` default to `false`. `allow_custom_theme_paths` must remain `false`. |
| `[metrics]` | `window_days = 365` (1–365). `include_language_bytes` and `include_project_counts` default to `true`; `include_contribution_calendar` and `include_releases` default to `false`. See cross-field rules below. |
| `[modules]` | `identity`, `projects`, `organizations`, `technology`, and `telemetry` default to `true`; `contributions`, `constellation`, `timeline`, and `research` default to `false`. `order` defaults to those nine names in the order listed. It must list every enabled module, may list disabled ones, and cannot repeat a name. |
| `[theme]` | `name = "command-centre"` (only accepted theme), `variant = "both"` (also accepts `light` or `dark`), `reduced_motion = true`. `accent` is optional and must use `#RRGGBB` with six hex digits. |
| `[research]` | `entries = []`, up to 12 entries. Each requires nonblank `title` (at most 100 characters) and `summary` (300), and a `status`: `exploring`, `building`, `published`, or `paused`. A display `url` is optional. |
| `[output]` | `readme`, `svg`, and `json` default to `true`; `website` defaults to `false`. `profile_template = "profile/README.template.md"` and `managed_assets = "assets/devsignal"`. See local path rules below. |

- **Project names:** Use `owner/repo`. Owners follow `username` syntax; repository names have 1–100 ASCII letters, digits, dots, underscores, or hyphens, and cannot be `.` or `..`. Each of `include`, `exclude`, and `featured` rejects case-insensitive duplicates. Each featured `repo` must be in `include` and not in `exclude`, ignoring ASCII case.
- **Featured projects:** `repo` is required; `lifecycle` defaults to `unspecified` (also accepts `active`, `maintained`, `experiment`, `archived`), `order` is a signed 32-bit integer defaulting to `0`, and `tags` defaults to `[]` (up to 12 nonblank strings, at most 40 characters each). Optional fields are `role` (`maintainer`, `contributor`, `founder`, `collaborator`, or `other`), `label` (80 characters), and `description` (300).
- **Display URLs:** Up to 2,048 characters. Use HTTPS with a dotted domain, no IP literal, user info, fragment, whitespace, control characters, or backslashes. Local and test suffixes `localhost`, `local`, `internal`, `test`, and `invalid` are rejected. This is a syntax check, not a DNS lookup or a guarantee that a URL is public.
- **Cross-field rules:** `include_contribution_calendar` must match `modules.contributions`; enabling both requires `privacy.mode = "public_profile_aggregate"`. `include_releases` must match `modules.timeline`.

## CLI and local paths

`--config` defaults to `devsignal.toml` and can go before or after `init` or `validate`. The config's parent directory, not necessarily the current directory, is the root for the template and managed assets paths.

- `devsignal init --username example` (optionally `--theme command-centre`) writes a starter config with an empty project selection and the profile template. Specify a clean relative config path with an existing, unlinked parent; do not prefix it with `./`. Init refuses to replace either file and does not create managed assets or a generated README. The two writes are not atomic; an I/O failure can leave partial initialization.
- `devsignal validate --config examples/minimal/devsignal.toml` runs read-only from the workspace root. It also accepts an explicitly selected absolute config path. The config must be a regular file, at most 128 KiB. If `output.readme` is `true`, the template must exist; validation checks path and file type, not its body. The managed assets directory does not have to exist. If either path exists, the template must be a regular file and managed assets a directory, regardless of output flags.
- Output paths and the relative path passed to `init` use `/`-separated segments: no empty segments, `.` or `..`, whitespace at segment edges, backslashes, colons, control characters, Unicode `Default_Ignorable_Code_Point` code points, or `.git`/`.devsignal` segments (case-insensitive). `validate` applies the segment rule to the config filename, not the caller-selected parent, which it canonicalizes. The config file and paths checked under the resolved parent reject symlinks and unexpected path types. The config filename, `README.md`, template, and managed assets must not overlap (equality or ancestry, compared with Unicode case folding and canonical equivalence). Filesystem checks do not make operations race-safe.
- `devsignal config schema` prints the config JSON Schema. `devsignal --version` (or `devsignal version`) prints the version; `devsignal doctor` prints the version and local capability summary. These commands do not need a config.

| Exit status | Meaning |
| --- | --- |
| `0` | Success; `init` and `validate` are silent. |
| `1` | Output failure (`DS_OUTPUT`). |
| `2` | Invalid usage (`DS_USAGE`), invalid config or input (`DS_CONFIG`), or a path or file operation failure (`DS_PATH`). |

## JSON Schema and semantic checks

The core helpers `devsignal_core::schema::config_v1()` and `devsignal_core::schema::snapshot_v1()` generate Draft 2020-12 JSON Schema. See the [config schema](../schemas/config-v1.schema.json) for the JSON-compatible shape of TOML data and the [fixture snapshot schema](../schemas/snapshot-v1.schema.json) for fixture JSON. The CLI emits only the config schema.

These schemas describe structure, not the full acceptance contract. `Config::parse` checks the version, value bounds, identifiers and display URLs, cross-field rules, and lexical output paths; the CLI additionally checks the file size and layout on disk. `Snapshot::parse_json` checks fixture semantics such as strict public demo scope and canonical project and organization URLs matching their identities. A decoded fixture is not proof of live repository visibility or permission to export.
