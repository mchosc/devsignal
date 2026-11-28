# DevSignal

DevSignal is a Rust CLI for building a developer portfolio. The offline Command Centre demo generates Markdown, light and dark SVGs, and a local HTML preview from synthetic fixtures. You can also initialize and validate a versioned profile config offline.

Separately, the activity preview can read GitHub history after you sign in, or work offline against local clones. It prints your authored language percentages and can prepare a local chart and a rounded summary for review. The demo never uses that data. Live profile generation and automatic GitHub publication are not implemented.

## Build

Install [Rustup](https://rustup.rs/) and put its binaries on your `PATH`. The workspace pins Rust 1.99.1 with rustfmt and Clippy in [rust-toolchain.toml](rust-toolchain.toml). From the workspace root, fetch the locked dependencies once, then build offline:

```sh
cargo fetch --locked &&
cargo build --locked --offline -p devsignal-cli
```

## Open the demo on macOS

From the workspace root, after building:

```sh
bin="$PWD/target/debug/devsignal"
"$bin" build --demo --theme command-centre --out .devsignal/demo-local &&
"$bin" check --input .devsignal/demo-local &&
preview=$("$bin" preview --input .devsignal/demo-local) &&
open "$preview"
```

Use a new name under `.devsignal/` for each build. The demo uses a fictional identity and bundled data, not your activity or local config. On other platforms, open the path printed by `preview` in your browser. See the [demo quickstart](docs/quickstart.md) and [metric definitions](docs/metrics.md).

## Try the config commands locally

From the workspace root, save the binary path before entering a new temporary folder:

```sh
devsignal_bin="$PWD/target/debug/devsignal"
smoke_dir=$(mktemp -d) && (
  cd "$smoke_dir" &&
  "$devsignal_bin" init --username example &&
  "$devsignal_bin" validate &&
  printf 'Validated starter in %s\n' "$smoke_dir"
)
```

To also save the config schema in that folder, run `"$devsignal_bin" config schema > "$smoke_dir/config-schema.json"`.

Both `init` and `validate` are silent on success. `init` creates a config with no projects selected and a starter profile template, not a generated README. `devsignal --version` prints the version and `devsignal doctor` prints a local capability summary; neither needs a config.

You can also run `target/debug/devsignal validate --config examples/minimal/devsignal.toml` from the workspace root. See the [minimal example](examples/minimal/) and the [configuration reference](docs/configuration.md).

## Preview your own coding activity

On macOS or Linux, install [GitHub CLI](https://cli.github.com/) and a recent Git, then run from the checkout after building:

```sh
gh auth login --hostname github.com --web --git-protocol https
./target/debug/devsignal activity github --list
./target/debug/devsignal activity github
```

Skip sign-in if you already have an active GitHub CLI session. `--list` shows the included repositories without fetching their histories. It can contain private names; do not share the output. Public and private repos discovered for your account are included by default. Use `--exclude-repo`, `--exclude-owner`, or `--exclude-private` to opt out before download. Add `--chart-preview` to make a private SVG draft. See the [activity guide](docs/activity.md) for troubleshooting, the offline clone workflow, and [how to export a reviewed summary](docs/activity.md#preview-and-export-a-chart).

## Development

After the initial fetch, run these checks from the workspace root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
```

The [GitHub workflow](.github/workflows/ci.yml) installs the pinned toolchain and fetches locked dependencies first, then runs Clippy, tests, and the release build offline.

See [contributing](CONTRIBUTING.md), [security reporting](SECURITY.md), and the [MIT license](LICENSE).
