# Preview your all-time coding activity locally

The activity commands preview your authored changes by language across public and private repositories. You can optionally prepare a local chart and export its rounded summary after review. DevSignal does not publish or change your GitHub repositories. Ensure you have permission before disclosing any derived result: rounded percentages can still reveal information about private work.

## Discover repositories with GitHub sign-in

On macOS or Linux, install a recent [GitHub CLI](https://cli.github.com/) and Git. The Git binary on your `PATH` must accept `git --no-lazy-fetch --version`. From the engine checkout, fetch the locked Rust dependencies once and build:

```sh
cargo fetch --locked &&
cargo build --release --locked --offline -p devsignal-cli
```

If you aren't signed in, use [GitHub CLI browser authentication](https://cli.github.com/manual/gh_auth_login). DevSignal delegates authentication to that session. It doesn't ask for your password or use ambient `GH_TOKEN` or `GITHUB_TOKEN` values:

```sh
gh auth login --hostname github.com --web --git-protocol https
```

List the scope locally without fetching history, then calculate the percentages:

```sh
./target/release/devsignal activity github --list
./target/release/devsignal activity github
```

`--list` prints repository names, including private names when selected. Don't share its output. By default discovery includes accessible personal, collaborator and organization repositories returned for the signed-in account. Opt out before history is downloaded. For example, replace the fictional names below with names from your list:

```sh
./target/release/devsignal activity github --exclude-private
./target/release/devsignal activity github --exclude-owner example-org --exclude-repo example-user/old-project
```

Owner and repository exclusions are case-insensitive, repeatable and apply to that invocation. `--exclude-private` excludes all nonpublic repositories, including internal ones. Unknown owner or repo exclusions are rejected so a typo cannot silently include a repo you meant to skip. Add `--list` to the same flags to inspect the filtered scope. Use `--include-repo owner/repo` to add a public project missing from account discovery; exclusions still take precedence.

GitHub mode downloads the full history reachable from each included default branch without checking out code. It overlaps up to four fetches and analyzes one history at a time, so up to five histories can occupy private temporary storage at once. Large histories can take significant disk space. The next run downloads them again; there is no persistent history cache. Normal completion and handled errors clean up temporary stores; abrupt termination can leave a `devsignal-github-*` directory in the system temp location. DevSignal does not modify GitHub repositories or publish reports.

The preview matches verified account emails returned by GitHub, your current ID-based GitHub noreply address, and exact historical addresses supplied with repeatable `--author`. It tells you if verified emails could not be read. Old or unlinked addresses may be missed. Repository discovery is limited by the GitHub session's affiliations and access; it cannot find every public project you contributed to.

### Progress and troubleshooting

- **Waiting or slow:** Progress goes to stderr, with updates about every 10 seconds during a long stage. Repositories can finish out of order. `Scan complete` gives elapsed repository-processing time, combined fetch time, and analysis time. Combined fetch time can exceed elapsed time because downloads overlap. If calling from code, drain stdout and stderr concurrently.
- **Git fetch failure:** Match `Repository N/M` to the Nth repository in `--list` with the same scope flags. Check access to that repository and verify its default branch exists, or explicitly exclude it. Share only the redacted progress lines and `DS_ACTIVITY` error when reporting a problem, not the repository list.
- **Time or size limit:** GitHub mode allows up to 1,000 repositories and 20 minutes for discovery and analysis. Try a smaller scope with exclusions, or the offline mode if you already have full clones. A failed run prints no partial percentages.
- **No eligible authored lines:** Check that the work reached a selected default branch and that its commit author addresses are linked to your account or supplied as aliases.

### Inspect `Unclassified` locally

```sh
./target/release/devsignal activity github --explain-unclassified
```

The optional section shows how *only the unclassified lines* split between documentation/text, config/data, files with no extension, and other extensions. Categories are guessed from the final filename suffix, not from file contents. Output uses fixed labels and prints no filenames, paths, custom extensions, or raw counts. The main language shares and their denominator stay unchanged. This is a fresh scan, not an explanation generated from an earlier report. The flag also works with `activity preview --selection` but not `--list`.

## Run offline against local clones

Keep your selection **outside any Git checkout**, for example at `~/.config/devsignal/activity.local.toml`, and readable only by you (mode `0600` is recommended). Do not add it to your profile config or CI. The engine ignores the conventional `activity.local.toml` name as a safeguard, but ignore rules never protect a file that's already tracked or a selection under another name. Replace the following synthetic emails, absolute clone paths, and refs with your own values locally.

```toml
schema_version = 1
authors = ["author@example.invalid", "secondary@example.invalid"]
exclude_paths = ["test/fixtures", "src/autogenerated"]

[[repositories]]
path = "/absolute/path/to/first-local-clone"
default_ref = "refs/remotes/origin/main"

[[repositories]]
path = "/absolute/path/to/second-local-clone"
default_ref = "refs/heads/main"
```

From the engine checkout, after the initial locked dependency fetch:

```sh
cargo build --release --locked --offline -p devsignal-cli &&
./target/release/devsignal activity preview --selection "$HOME/.config/devsignal/activity.local.toml"
```

The selection must be a regular UTF-8 file up to 64 KiB. Choose 1–32 exact author emails and 1–32 repositories. Relative exclusion prefixes are optional, apply to the whole run, and can name files or directories. The command is available on Unix and was tested on macOS with Git 2.56.1. It requires Git accepting `--no-lazy-fetch`; if the installed Git does not, use a newer Git. Use ordinary full clones with their own object stores, not linked worktrees, bare clones, shallow clones, or stores using alternates or promisor packs. No GitHub token is required.

## How to read the numbers

- **All time** means the history reachable from the selected default-branch tips. GitHub mode uses the branches it fetched; offline mode uses the as-is local refs and does not fetch. Non-merge commits brought in through a merge can count. Unmerged branches, unreachable history, uncommitted changes, issues, and reviews do not count.
- Only commits with an exact match to a selected Git author email count. No mailmap, coauthor trailer, or committer inference. Identical commit IDs in clones using the same object format count once; rebases and cherry-picks can produce different IDs for the same change.
- The metric is **lines added plus lines deleted**, not time, effort, quality, or current code size. Root commits count against the empty tree. Merge diffs, symlinks, submodules, and files Git treats as binary are skipped. Pure renames add no lines. For edits in a detected rename, the removed and added sides use their respective languages. Rename detection is heuristic: Git can report an unpaired rename as a deletion and an addition. Repository diff drivers and attributes are not applied.
- Classification is a fixed, extension-based mapping; ambiguous and unknown file types contribute to `Unclassified`. The calculator skips paths with a `vendor`, `node_modules`, `generated`, `third_party`, `target`, `dist`, or `build` component, ignoring ASCII case. Add exclusions for other generated or vendored files in your repos; detection is not exhaustive.
- Whole percentages use deterministic largest-remainder rounding. If no eligible author-attributed lines changed, the calculator reports no data, not an empty-looking 0% chart. No raw counts, repo information, author emails, or commit IDs appear in the report.

Both modes reject incomplete history and enforce limits of 32 MiB of stdout per Git subprocess, 100,000 listed non-merge commits per repository selection, and 30,000 analyzed unique commits per run. Offline mode has a five-minute time limit; avoid concurrent maintenance or metadata changes in selected clones while scanning them.

## Preview and export a chart

From the DevSignal checkout, run a fresh scan with the same scope options you want on the chart:

```sh
./target/release/devsignal activity github --chart-preview
```

The flag also works with `activity preview --selection`. It leaves the terminal totals unchanged and creates a new private folder under `.devsignal/`. Open the printed **Chart preview** SVG path in your browser and review the printed **Summary draft** JSON path. The chart shows each language's percentage of recognized-language changes, calculated from exact counts, with a separate note on what percentage of all eligible changes had a recognized language. No recognized lines means no draft. Language rows that round to 0% are omitted.

Once you've reviewed the chart and are comfortable sharing it, substitute the paths and the **Approval SHA-256** printed for that run:

```sh
./target/release/devsignal activity chart export \
  --draft '.devsignal/activity-chart-REPLACE_ME/summary.draft.json' \
  --approve 'PASTE_THE_REVIEWED_SHA256' \
  --out '.devsignal/activity-summary.json'
```

Export does not rescan. A changed draft or mismatched hash is rejected, and export never replaces an existing file. Choose a new output name for an update. Preview and export require trusted local directories; do not use a shared, writable checkout or destination. The hash binds the reviewed bytes; it does not prove that it is safe to publish them. Review again if the scope or numbers change.

The version-1 summary contains only `schema_version`, `recognized_percent` (rounded coverage of all eligible changes), and `languages` (unique recognized language labels with positive integer percentages summing to 100). It has no repo identifiers, author emails, raw counts, timestamps, or private/public split. A separate offline renderer validates this format and emits a static SVG without GitHub access:

```sh
(set -C; ./target/release/devsignal activity chart render \
  --summary '.devsignal/activity-summary.json' > '.devsignal/activity-chart.svg')
```

## Privacy and publication

Keep GitHub CLI credentials, raw data, private selections, and drafts out of this repository and CI. Keep scratch output under `.devsignal/` or outside Git. Only the summary you explicitly reviewed and exported is intended as input for a future profile workflow. The renderer validates the format, not your authorization to disclose it. No workflow has been installed; none of these commands uploads, commits, or publishes anything.
