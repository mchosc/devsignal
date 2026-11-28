# Run the offline Command Centre demo

From the DevSignal engine checkout, with the pinned Rust toolchain available:

```sh
cargo fetch --locked &&
cargo build --release --locked --offline -p devsignal-cli
```

The first fetch prepares the build cache. The following demo commands require no network, credential, or local config:

```sh
bin="$PWD/target/release/devsignal"
"$bin" build --demo --theme command-centre --out .devsignal/demo-local &&
"$bin" check --input .devsignal/demo-local &&
"$bin" preview --input .devsignal/demo-local
```

Open the printed absolute HTML path in a browser. On macOS, from the same checkout:

```sh
preview=$("$bin" preview --input .devsignal/demo-local) && open "$preview"
```

The preview follows your browser's light/dark preference. It has real text and links so the preview remains useful without the images. The synthetic profile, repository links, and activity buckets are examples, not verified GitHub data or personal activity. See [how the numbers are calculated](metrics.md).

The staging root must be a direct child of `.devsignal/` in the current directory. Build uses a new or empty directory and never replaces a nonempty one. It writes a README, paired SVGs, sanitized fixture snapshot, manifest, and standalone preview. A failed build can leave an incomplete directory; use a new name for the next attempt. `check` and `preview` are read-only and accept only the unchanged output of this bundled demo. The demo runs without a local server, does not connect to GitHub, and cannot export to a profile repository. The staging checks are not a race-safe publishing mechanism.

For config commands and their separate template, see the [configuration reference](configuration.md). To preview your own authored changes instead of synthetic demo data, see the [activity guide](activity.md).
