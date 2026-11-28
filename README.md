# DevSignal

DevSignal is a Rust engine for generating a developer portfolio from curated data. The first product milestone is an offline Command Centre demo with static Markdown and SVG.

This checkout contains only the engine bootstrap. The demo, live GitHub data collection, preview, and profile publication are not yet available.

## Development

Install [Rustup](https://rustup.rs/) and put its binaries on your `PATH`. The workspace pins Rust 1.99.1 with rustfmt and Clippy in [rust-toolchain.toml](rust-toolchain.toml). Run these checks from the workspace root:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --release --locked --offline
```

The bootstrap workspace has no third-party runtime dependencies. Rustup may need network access to install the pinned toolchain and components, and the separate RustSec audit may need it to update the advisory database.

See [contributing](CONTRIBUTING.md), [security reporting](SECURITY.md), and the [MIT license](LICENSE).
