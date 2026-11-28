//! Explicit GitHub acquisition; the public profile pipeline never invokes this module.

use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    fmt::Write as _,
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use serde::Deserialize;

use crate::{ActivityPreviewOptions, Error, write_stdout};

use super::{
    git::{self, Git, Measurement},
    report, valid_email,
};

mod progress;
mod scan;
use progress::Progress;

const MAX_REPOS: usize = 1000;
const REPOS: &str = "user/repos?visibility=all&affiliation=owner,collaborator,organization_member&sort=full_name&direction=asc&per_page=100";
const INPUT: Error = Error::Input("invalid GitHub activity scope or author alias");
const API: Error = Error::Activity(
    "could not read GitHub account data; check gh auth status --hostname github.com and repository permissions",
);
const DISCOVERY: Error =
    Error::Activity("GitHub repository discovery was incomplete or exceeded the supported scope");
const FETCH: Error = Error::Activity(
    "Git could not fetch the included default branch; check repository access and the branch, or use --list with the same scope flags to identify it by number",
);
const STORAGE: Error = Error::Activity("could not prepare temporary storage for GitHub activity");

#[derive(Deserialize)]
struct Account {
    login: String,
    id: u64,
}
#[derive(Deserialize)]
struct Email {
    email: String,
    verified: bool,
}
#[derive(Deserialize, PartialEq, Eq)]
struct Repo {
    id: u64,
    full_name: String,
    private: bool,
    visibility: String,
    default_branch: String,
}

impl Repo {
    fn owner(&self) -> &str {
        self.full_name.split('/').next().unwrap_or_default()
    }
    fn nonpublic(&self) -> bool {
        self.visibility != "public"
    }
}

pub(super) fn preview(
    list: bool,
    repo_rules: &[String],
    extra_public: &[String],
    owner_rules: &[String],
    exclude_private: bool,
    aliases: &[String],
    options: &ActivityPreviewOptions,
) -> Result<(), Error> {
    if repo_rules.len() > MAX_REPOS
        || owner_rules.len() > MAX_REPOS
        || extra_public.len() > 32
        || !extra_public.iter().all(|name| valid_repo(name))
        || aliases.len() > 32
        || !repo_rules.iter().all(|name| valid_repo(name))
        || !owner_rules.iter().all(|name| valid_login(name))
        || !aliases.iter().all(|email| valid_email(email))
    {
        return Err(INPUT);
    }
    Progress::run(!list, |progress| {
        let deadline = Instant::now() + Duration::from_secs(20 * 60);
        let root = tempfile::Builder::new()
            .prefix("devsignal-github-")
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
            .map_err(|_| STORAGE)?;
        let git = Git {
            cwd: root.path(),
            deadline,
            cancel: None,
        };
        progress.phase(0, "Checking GitHub sign-in");
        let account: Account = api(root.path(), deadline, "user", false)?;
        if !valid_login(&account.login) || account.id == 0 {
            return Err(API);
        }
        progress.phase(0, "Discovering repositories");
        let pages: Vec<Vec<Repo>> = api(root.path(), deadline, REPOS, true)?;
        let discovered = inventory(pages)?;
        let discovered_count = discovered.len();
        let mut names = discovered
            .iter()
            .map(|repo| repo.full_name.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        let mut extras = Vec::new();
        for name in extra_public {
            if !names.insert(name.to_ascii_lowercase()) {
                continue;
            }
            let repo: Repo = api(root.path(), deadline, &format!("repos/{name}"), false)?;
            if !repo.full_name.eq_ignore_ascii_case(name) || repo.nonpublic() {
                return Err(Error::Activity(
                    "supplemental repositories must be public and match the requested name",
                ));
            }
            extras.push(repo);
        }
        let supplemental_count = extras.len();
        let inventory = inventory(vec![discovered, extras])?;
        let mut skipped = 0;
        let mut selected = Vec::new();
        for repo in &inventory {
            if (exclude_private && repo.nonpublic())
                || repo_rules
                    .iter()
                    .any(|rule| repo.full_name.eq_ignore_ascii_case(rule))
                || owner_rules
                    .iter()
                    .any(|rule| repo.owner().eq_ignore_ascii_case(rule))
            {
                skipped += 1;
            } else {
                selected.push(repo);
            }
        }
        if repo_rules.iter().any(|rule| {
            !inventory
                .iter()
                .any(|repo| repo.full_name.eq_ignore_ascii_case(rule))
        }) || owner_rules.iter().any(|rule| {
            !inventory
                .iter()
                .any(|repo| repo.owner().eq_ignore_ascii_case(rule))
        }) {
            return Err(Error::Input(
                "an activity exclusion did not match any discovered repository; use --list to inspect scope",
            ));
        }
        if list {
            let mut text =
                String::from("GitHub activity scope (local list; no history downloaded)\n");
            for repo in selected {
                writeln!(text, "{}  [{}]", repo.full_name, repo.visibility)
                    .map_err(|_| Error::Output)?;
            }
            writeln!(text, "{discovered_count} discovered; {supplemental_count} added; {skipped} excluded. Discovery is limited by account access and affiliations.").map_err(|_| Error::Output)?;
            return write_stdout(text.as_bytes());
        }
        if selected.is_empty() {
            return Err(Error::Activity(
                "no repositories are included in the GitHub activity scope",
            ));
        }
        progress.phase(
            0,
            format!("Validating {} included default branches", selected.len()),
        );
        git.run(None, None, &["--version"]).map_err(|error| {
            preserve_limit(
                error,
                Error::Activity("Git with --no-lazy-fetch support is required"),
            )
        })?;
        let refs = selected
            .iter()
            .map(|repo| {
                let name = format!("refs/heads/{}", repo.default_branch);
                git.run(None, None, &["check-ref-format", &name])
                    .map_err(|error| preserve_limit(error, DISCOVERY))?;
                Ok(name)
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let mut authors = BTreeSet::from([format!(
            "{}+{}@users.noreply.github.com",
            account.id, account.login
        )]);
        authors.extend(aliases.iter().cloned());
        progress.phase(0, "Resolving commit author identities");
        let email_lookup =
            match api::<Vec<Vec<Email>>>(root.path(), deadline, "user/emails?per_page=100", true) {
                Err(error @ Error::ActivityLimit(_)) => return Err(error),
                lookup => lookup,
            };
        let mut verified_count = 0;
        if let Ok(pages) = &email_lookup {
            for email in pages
                .iter()
                .flatten()
                .filter(|entry| entry.verified && valid_email(&entry.email))
            {
                verified_count += 1;
                authors.insert(email.email.clone());
            }
        }
        let mut measure = Measurement::new(&authors, &[], options.explain_unclassified);
        let scan::Scanned { analyzed, empty } =
            scan::scan(&git, &selected, &refs, &mut measure, progress)?;
        let identity = if email_lookup.is_err() {
            "Verified-email lookup was unavailable. Attribution used the current ID-based noreply address and any supplied aliases only."
        } else if verified_count == 0 {
            "No verified account emails were returned. Attribution used the current ID-based noreply address and any supplied aliases only."
        } else {
            "Attribution used verified account emails, the current ID-based noreply address, and supplied aliases."
        };
        report(
            &measure.totals,
            &format!(
                "GitHub scope: {analyzed} histories analyzed, {empty} empty, {skipped} excluded, {discovered_count} discovered, {supplemental_count} added. Repositories outside this login’s discoverable affiliations or permissions may be missing. {identity} Unlinked or historical author addresses may be missed; add them with --author."
            ),
            options.chart_preview,
        )
    })
}

fn preserve_limit(error: Error, context: Error) -> Error {
    if matches!(error, Error::ActivityLimit(_)) {
        error
    } else {
        context
    }
}

fn inventory(pages: Vec<Vec<Repo>>) -> Result<Vec<Repo>, Error> {
    let mut names = BTreeMap::new();
    let mut ids = BTreeSet::new();
    if pages.len() > MAX_REPOS / 100 + 1 {
        return Err(DISCOVERY);
    }
    for repo in pages.into_iter().flatten() {
        if repo.id == 0
            || !valid_repo(&repo.full_name)
            || !matches!(
                (repo.visibility.as_str(), repo.private),
                ("public", false) | ("private" | "internal", true)
            )
            || repo.default_branch.is_empty()
            || repo.default_branch.len() > 240
            || repo
                .default_branch
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(DISCOVERY);
        }
        let key = repo.full_name.to_ascii_lowercase();
        if let Some(known) = names.get(&key) {
            if known != &repo {
                return Err(DISCOVERY);
            }
            continue;
        }
        if !ids.insert(repo.id) || names.len() >= MAX_REPOS {
            return Err(DISCOVERY);
        }
        names.insert(key, repo);
    }
    Ok(names.into_values().collect())
}

fn valid_login(value: &str) -> bool {
    // Enterprise Managed Users have names with an underscore suffix.
    (1..=100).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn valid_repo(name: &str) -> bool {
    name.split_once('/').is_some_and(|(owner, repo)| {
        valid_login(owner)
            && (1..=100).contains(&repo.len())
            && !matches!(repo, "." | "..")
            && repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    })
}

fn api<T: serde::de::DeserializeOwned>(
    cwd: &Path,
    deadline: Instant,
    endpoint: &str,
    pages: bool,
) -> Result<T, Error> {
    let mut cmd = Command::new("gh");
    cmd.current_dir(cwd)
        .env_clear()
        .env("PATH", git::absolute_path());
    credential_context(&mut cmd, "HOME");
    cmd.args([
        "api",
        "--hostname",
        "github.com",
        "--method",
        "GET",
        "-H",
        "X-GitHub-Api-Version: 2026-03-10",
    ]);
    if pages {
        cmd.args(["--paginate", "--slurp"]);
    }
    // An absolute URL bypasses gh's configurable alternate API host.
    let url = format!("https://api.github.com/{endpoint}");
    let bytes = git::collect(cmd.arg(url), deadline, 16 * 1024 * 1024)
        .map_err(|error| preserve_limit(error, API))?;
    serde_json::from_slice(&bytes).map_err(|_| API)
}

pub(super) fn credential_context(cmd: &mut Command, home_key: &str) {
    for (key, source) in [
        (home_key, "HOME"),
        ("XDG_CONFIG_HOME", "XDG_CONFIG_HOME"),
        ("GH_CONFIG_DIR", "GH_CONFIG_DIR"),
    ] {
        if let Some(value) = env::var_os(source).filter(|value| Path::new(value).is_absolute()) {
            cmd.env(key, value);
        }
    }
    if let Some(bus) = env::var_os("DBUS_SESSION_BUS_ADDRESS")
        .filter(|value| value.as_encoded_bytes().starts_with(b"unix:"))
    {
        cmd.env("DBUS_SESSION_BUS_ADDRESS", bus);
    }
    cmd.env("GH_HOST", "github.com")
        .env("GH_TELEMETRY", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GH_NO_EXTENSION_UPDATE_NOTIFIER", "1");
}
