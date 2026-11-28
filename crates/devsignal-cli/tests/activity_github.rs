#![cfg(unix)]

#[allow(dead_code)]
#[path = "activity/support.rs"]
mod support;

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use support::{AUTHOR, OTHER, commit, git, repo, write};

const ACCOUNT: &str = "fixture-account_managed";
const PUBLIC: &str = "fixture-account/public-one";
const PRIVATE: &str = "fixture-account/private-one";
const ORG: &str = "fixture-org/collaborator-one";
const OUTSIDE: &str = "outside-owner/open-source";

struct Fixture {
    root: tempfile::TempDir,
    gh: PathBuf,
    fetches: PathBuf,
    pages: PathBuf,
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
}

fn executable(path: &Path, content: &str) {
    fs::write(path, content).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn response(id: u64, name: &str, private: bool) -> serde_json::Value {
    serde_json::json!({ "id": id, "full_name": name, "private": private,
        "visibility": if private { "private" } else { "public" }, "default_branch": "main" })
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        let bin = dir.join("bin");
        fs::create_dir(&bin).unwrap();
        let fetches = dir.join("fetches");
        let pages = dir.join("repos.json");
        let fixture = fs::canonicalize(dir).unwrap();
        let git_path = std::env::split_paths(&std::env::var_os("PATH").unwrap())
            .filter(|path| path.is_absolute())
            .map(|path| path.join("git"))
            .find(|path| path.is_file())
            .unwrap();
        let public = repo(dir, "public");
        write(&public, "ours.rs", b"one\ntwo\n");
        commit(&public, AUTHOR);
        write(&public, "not-verified-sentinel.java", b"one\ntwo\nthree\n");
        commit(&public, OTHER);
        git(&public, &["checkout", "-qb", "not-merged"]);
        write(&public, "not-merged.ts", b"ignore this\n");
        commit(&public, AUTHOR);
        let private = repo(dir, "private");
        write(&private, "secret-sentinel.py", b"one\ntwo\n");
        commit(&private, &format!("101+{ACCOUNT}@users.noreply.github.com"));
        let org = repo(dir, "org");
        write(&org, "ours.go", b"one\ntwo\nthree\nfour\n");
        commit(&org, AUTHOR);
        let gh = bin.join("gh");
        executable(
            &gh,
            &format!(
                r#"#!/bin/sh
set -eu
[ "$HOME" = {fixture_home} ]
if [ "$*" = 'auth git-credential get' ]; then
  [ "${{GH_TELEMETRY:-}}" = 0 ]
  printf 'protocol=https\nhost=github.com\nusername=fixture\npassword=synthetic\n'
  exit 0
fi
[ "$1" = api ]
[ "$2" = --hostname ] && [ "$3" = github.com ]
[ -z "${{GH_TOKEN:-}}" ] && [ -z "${{GITHUB_TOKEN:-}}" ]
[ "${{GH_TELEMETRY:-}}" = 0 ]
[ "${{DBUS_SESSION_BUS_ADDRESS:-}}" = 'unix:path=/tmp/synthetic-bus' ]
case "$*" in *'X-GitHub-Api-Version: 2026-03-10'*' https://api.github.com/'*) ;; *) exit 90;; esac
case "$*" in
  *'user/repos?'*) case "$*" in *--paginate*--slurp*) ;; *) exit 91;; esac; /bin/cat {} ;;
  *'user/emails?'*) printf '%s\n' '[[{{"email":"{AUTHOR}","verified":true}},{{"email":"{OTHER}","verified":false}}]]' ;;
  *'/repos/outside-owner/open-source') printf '%s\n' '{{"id":4,"full_name":"outside-owner/open-source","private":false,"visibility":"public","default_branch":"main"}}' ;;
  *'/repos/outside-owner/secret') printf '%s\n' '{{"id":5,"full_name":"outside-owner/secret","private":true,"visibility":"private","default_branch":"main"}}' ;;
  *'/user') printf '%s\n' '{{"login":"{ACCOUNT}","id":101}}' ;;
  *) exit 92 ;;
esac
"#,
                quote(&pages),
                fixture_home = quote(dir)
            ),
        );
        executable(
            &bin.join("git"),
            &format!(
                r#"#!/bin/sh
set -eu
real={real}
for arg do
  case "$arg" in
    --git-dir=*) git_dir=$arg ;;
    credential.helper=!*) helper=$arg ;;
    +refs/heads/*:refs/heads/devsignal-preview) refspec=$arg ;;
    fetch|ls-remote) operation="$arg" ;;
    https://github.com/fixture-account/public-one.git) url="$arg"; origin={public} ;;
    https://github.com/fixture-account/private-one.git) url="$arg"; origin={private} ;;
    https://github.com/fixture-org/collaborator-one.git) url="$arg"; origin={org} ;;
    https://github.com/outside-owner/open-source.git) url="$arg"; origin={org} ;;
    https://github.com/fixture-account/z-fetch-fail-sentinel.git) url="$arg"; origin=failed ;;
    https://*|http://*) exit 89 ;;
  esac
done
wait_for() {{
  i=0
  until [ -f "$1" ]; do
    [ "$i" -lt 80 ] || exit 82
    i=$((i + 1))
    /bin/sleep .05
  done
}}
if [ -f {root}/analysis-cancel ]; then
  case " $* " in
    *' rev-list '*) : > {root}/analysis-started; /bin/sleep 12; : > {root}/analysis-finished ;;
  esac
fi
if [ "${{operation:-}}" = fetch ]; then
  if [ -f {root}/analysis-cancel ]; then
    case "$url" in */z-fetch-fail-sentinel.git) wait_for {root}/analysis-started ;; esac
  fi
  if [ -f {root}/overlap ]; then
    case "$url" in
      */private-one.git) wait_for {root}/public-started ;;
      */public-one.git) : > {root}/public-started ;;
    esac
  fi
  if [ -f {root}/cancel ]; then
    case "$url" in
      */public-one.git) : > {root}/public-started; /bin/sleep 15; : > {root}/public-finished ;;
      */z-fetch-fail-sentinel.git) wait_for {root}/public-started ;;
    esac
  fi
  [ "$origin" != failed ] || exit 88
  [ "${{GIT_ALLOW_PROTOCOL:-}}" = https ]
  case "$*" in *'--no-tags --no-recurse-submodules'*) ;; *) exit 86;; esac
  case "$git_dir" in --git-dir={root}/*) ;; --git-dir=*/devsignal-github-*/*) ;; *) exit 85;; esac
  [ "$HOME" != {fixture_home} ]
  if [ "$(uname)" = Darwin ]; then
    [ "$(stat -f '%Lp' "$PWD")" = 700 ]
  else
    [ "$(stat -c '%a' "$PWD")" = 700 ]
  fi
  printf 'protocol=https\nhost=github.com\n\n' | "$real" "$git_dir" -c credential.helper= -c "$helper" credential fill >/dev/null
  printf '%s\n' "$url" >> {fetches}
  export GIT_ALLOW_PROTOCOL=file
  exec "$real" "$git_dir" fetch --quiet --no-tags --no-recurse-submodules "$origin" "$refspec"
fi
[ "${{operation:-}}" != ls-remote ]
exec "$real" "$@"
"#,
                real = quote(&git_path),
                public = quote(&public),
                private = quote(&private),
                org = quote(&org),
                root = quote(&fixture),
                fixture_home = quote(dir),
                fetches = quote(&fetches)
            ),
        );
        let result = Self {
            root,
            gh,
            fetches,
            pages,
        };
        result.set_pages(serde_json::json!([
            [response(1, PUBLIC, false), response(2, PRIVATE, true)],
            [response(3, ORG, true)]
        ]));
        result
    }

    fn set_pages(&self, pages: serde_json::Value) {
        fs::write(&self.pages, pages.to_string()).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        let root = self.root.path();
        Command::new(env!("CARGO_BIN_EXE_devsignal"))
            .current_dir(root)
            .env_clear()
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", root.join("bin").display()),
            )
            .env("TMPDIR", root)
            .env("HOME", root)
            .env("GH_TELEMETRY", "1")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/tmp/synthetic-bus")
            .env("GH_TOKEN", "ambient-credential-sentinel")
            .env("GITHUB_TOKEN", "ambient-credential-sentinel")
            .args(["activity", "github"])
            .args(args)
            .output()
            .unwrap()
    }

    fn fetches(&self) -> String {
        fs::read_to_string(&self.fetches).unwrap_or_default()
    }
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.lines().all(|line| line.starts_with("DevSignal: ")));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("All time (local preview)") && !text.contains("sentinel"));
    text
}

#[test]
fn github_defaults_to_all_discovered_affiliations_without_names_in_preview() {
    let fixture = Fixture::new();
    let output = fixture.run(&[]);
    let progress = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(progress.contains("Discovering repositories"), "{progress}");
    assert!(progress.contains("Repository 1/3: fetching"), "{progress}");
    assert!(progress.contains("Repository 1/3: analyzing"), "{progress}");
    assert!(progress.contains("fetch time:") && progress.contains("analysis time:"));
    assert!(!progress.contains("fixture-") && !progress.contains("sentinel"));
    let text = success(output);
    assert!(text.contains("Go  50%\nPython  25%\nRust  25%\n"), "{text}");
    assert!(text.contains("3 histories"), "{text}");
    assert!(!text.contains(ACCOUNT) && !text.contains("fixture-org"));
    assert_eq!(fixture.fetches().lines().count(), 3);
}

#[test]
fn github_explains_unclassified_without_printing_private_names() {
    let fixture = Fixture::new();
    let no_history = fixture.run(&["--list", "--explain-unclassified"]);
    assert_eq!(no_history.status.code(), Some(2));
    assert!(no_history.stdout.is_empty() && fixture.fetches().is_empty());
    let report = success(fixture.run(&["--explain-unclassified"]));
    assert!(report.contains("No eligible unclassified lines changed."));
    let repo = fixture.root.path().join("private");
    write(&repo, "guide-sentinel.md", b"private path marker\n");
    commit(&repo, &format!("101+{ACCOUNT}@users.noreply.github.com"));
    let report = success(fixture.run(&["--explain-unclassified"]));
    assert!(report.contains("Unclassified  11%\n"));
    assert!(report.contains("Documentation / text  100%"));
    assert!(!report.contains(PRIVATE) && !report.contains(ACCOUNT));
}

#[test]
fn github_chart_preview_uses_only_selected_histories_and_rejects_list() {
    let fixture = Fixture::new();
    let list = fixture.run(&["--list", "--chart-preview"]);
    assert_eq!(list.status.code(), Some(2));
    assert!(list.stdout.is_empty() && fixture.fetches().is_empty());
    let report = success(fixture.run(&["--exclude-private", "--chart-preview"]));
    assert!(report.contains("Rust  100%\n") && report.contains("Approval SHA-256: "));
    let path = report
        .lines()
        .find_map(|line| line.strip_prefix("Summary draft: "))
        .unwrap();
    let bytes = fs::read(fixture.root.path().join(path)).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bytes).unwrap(),
        serde_json::json!({"schema_version":1,"recognized_percent":100,"languages":[{"language":"Rust","percent":100}]})
    );
    assert_eq!(
        fixture.fetches(),
        format!("https://github.com/{PUBLIC}.git\n")
    );
}

#[test]
fn list_is_local_and_opt_out_applies_before_history_fetch() {
    let fixture = Fixture::new();
    let list = fixture.run(&[
        "--list",
        "--exclude-owner",
        "FIXTURE-ORG",
        "--exclude-repo",
        "FIXTURE-ACCOUNT/PRIVATE-ONE",
    ]);
    assert!(
        list.status.success(),
        "{}",
        String::from_utf8_lossy(&list.stderr)
    );
    let list = String::from_utf8(list.stdout).unwrap();
    assert!(list.contains(PUBLIC) && !list.contains(PRIVATE) && !list.contains(ORG));
    assert!(fixture.fetches().is_empty());
    let text = success(fixture.run(&[
        "--exclude-owner",
        "FIXTURE-ORG",
        "--exclude-repo",
        "FIXTURE-ACCOUNT/PRIVATE-ONE",
    ]));
    assert!(text.contains("Rust  100%"));
    assert_eq!(
        fixture.fetches(),
        format!("https://github.com/{PUBLIC}.git\n")
    );
    let fixture = Fixture::new();
    let text = success(fixture.run(&["--exclude-private"]));
    assert!(text.contains("Rust  100%"));
    assert_eq!(
        fixture.fetches(),
        format!("https://github.com/{PUBLIC}.git\n")
    );
}

#[test]
fn rejects_untrusted_metadata_before_fetch_and_never_shows_partial_shares() {
    let fixture = Fixture::new();
    fixture.set_pages(serde_json::json!([[
        response(1, PUBLIC, false),
        response(2, "fixture-account/../sentinel", true)
    ]]));
    let invalid = fixture.run(&[]);
    assert_eq!(invalid.status.code(), Some(5));
    assert!(invalid.stdout.is_empty() && fixture.fetches().is_empty());
    fixture.set_pages(serde_json::json!([[
        response(1, PUBLIC, false),
        response(2, "fixture-account/z-fetch-fail-sentinel", true)
    ]]));
    let failed = fixture.run(&[]);
    assert_eq!(failed.status.code(), Some(5));
    assert!(failed.stdout.is_empty());
    let diagnostic = String::from_utf8_lossy(&failed.stderr);
    assert!(!diagnostic.contains("sentinel"));
    assert!(
        diagnostic.contains("Repository 2/2: fetching"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("Git could not fetch the included default branch"));
    assert!(fixture.fetches().lines().count() <= 1);
}

#[test]
fn slow_fetch_does_not_block_other_repositories() {
    let fixture = Fixture::new();
    write(fixture.root.path(), "overlap", b"");
    let result = fixture.run(&[]);
    let report = success(result);
    assert!(report.contains("Go  50%\nPython  25%\nRust  25%\n"));
    assert_eq!(fixture.fetches().lines().count(), 3);
}

#[test]
fn failed_fetch_cancels_other_active_downloads() {
    let fixture = Fixture::new();
    write(fixture.root.path(), "cancel", b"");
    fixture.set_pages(serde_json::json!([[
        response(1, PUBLIC, false),
        response(2, "fixture-account/z-fetch-fail-sentinel", true)
    ]]));
    let started = std::time::Instant::now();
    let failed = fixture.run(&[]);
    assert_eq!(failed.status.code(), Some(5));
    assert!(failed.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&failed.stderr)
            .contains("Git could not fetch the included default branch")
    );
    assert!(fixture.root.path().join("public-started").is_file());
    assert!(!fixture.root.path().join("public-finished").exists());
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
}

#[test]
fn failed_fetch_interrupts_active_analysis_and_keeps_its_own_diagnostic() {
    let fixture = Fixture::new();
    write(fixture.root.path(), "analysis-cancel", b"");
    fixture.set_pages(serde_json::json!([[
        response(1, PUBLIC, false),
        response(2, "fixture-account/z-fetch-fail-sentinel", true)
    ]]));
    let failed = fixture.run(&[]);
    assert_eq!(failed.status.code(), Some(5));
    assert!(failed.stdout.is_empty());
    let diagnostic = String::from_utf8_lossy(&failed.stderr);
    assert!(
        diagnostic.contains("Repository 2/2: fetch failed"),
        "{diagnostic}"
    );
    assert!(diagnostic.contains("Git could not fetch the included default branch"));
    assert!(fixture.root.path().join("analysis-started").is_file());
    assert!(!fixture.root.path().join("analysis-finished").exists());
}

#[test]
fn explicitly_includes_missed_public_history_but_not_nondiscovered_private_repos() {
    let fixture = Fixture::new();
    let output = fixture.run(&["--include-repo", "outside-owner/secret"]);
    assert_eq!(output.status.code(), Some(5));
    assert!(output.stdout.is_empty() && fixture.fetches().is_empty());
    let report = success(fixture.run(&["--include-repo", OUTSIDE]));
    assert!(report.contains("Go  50%\nPython  25%\nRust  25%\n"));
    assert!(report.contains("4 histories") && !report.contains(OUTSIDE));
    assert!(
        fixture
            .fetches()
            .contains(&format!("https://github.com/{OUTSIDE}.git"))
    );
}

#[test]
fn discovery_auth_failure_does_not_use_ambient_token_or_fetch() {
    let fixture = Fixture::new();
    executable(
        &fixture.gh,
        "#!/bin/sh\nprintf 'credential-sentinel\\n' >&2\nexit 1\n",
    );
    let failed = fixture.run(&[]);
    assert_eq!(failed.status.code(), Some(5));
    assert!(failed.stdout.is_empty() && fixture.fetches().is_empty());
    assert!(!String::from_utf8_lossy(&failed.stderr).contains("sentinel"));
}
