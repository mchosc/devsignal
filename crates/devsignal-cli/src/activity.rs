//! Explicit local activity preview. Neither public config nor renderer reads this input.

use std::{
    collections::BTreeSet,
    fmt::Write as _,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

use devsignal_core::{activity::LineCounts, config::safe_output_path};
use serde::Deserialize;

use crate::{ActivityCommand, ActivityPreviewOptions, Error, write_stdout};

mod chart;
mod git;
mod github;

pub(crate) fn run(command: ActivityCommand) -> Result<(), Error> {
    match command {
        ActivityCommand::Preview { selection, options } => preview(&selection, &options),
        ActivityCommand::Github {
            list,
            exclude_repo,
            include_repo,
            exclude_owner,
            exclude_private,
            author,
            options,
        } => github::preview(
            list,
            &exclude_repo,
            &include_repo,
            &exclude_owner,
            exclude_private,
            &author,
            &options,
        ),
        ActivityCommand::Chart { command } => chart::run(command),
    }
}

const INVALID: Error = Error::Input("invalid local activity selection; see the activity guide");
const MAX_SELECTION_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selection {
    schema_version: u32,
    authors: Vec<String>,
    repositories: Vec<Repository>,
    #[serde(default)]
    exclude_paths: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Repository {
    path: PathBuf,
    default_ref: String,
}

impl Selection {
    fn read(path: &Path) -> Result<Self, Error> {
        if !fs::symlink_metadata(path).map_err(|_| INVALID)?.is_file() {
            return Err(INVALID);
        }
        let file = File::open(path).map_err(|_| INVALID)?;
        if !file.metadata().map_err(|_| INVALID)?.is_file() {
            return Err(INVALID);
        }
        let mut bytes = Vec::new();
        file.take((MAX_SELECTION_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| INVALID)?;
        if bytes.len() > MAX_SELECTION_BYTES {
            return Err(INVALID);
        }
        let selection: Self = toml::from_str(std::str::from_utf8(&bytes).map_err(|_| INVALID)?)
            .map_err(|_| INVALID)?;
        if selection.schema_version != 1
            || !(1..=32).contains(&selection.authors.len())
            || !(1..=32).contains(&selection.repositories.len())
            || !selection.authors.iter().all(|email| valid_email(email))
            || selection.authors.iter().collect::<BTreeSet<_>>().len() != selection.authors.len()
            || selection.exclude_paths.len() > 128
            || !selection
                .exclude_paths
                .iter()
                .all(|path| path.len() <= 1024 && safe_output_path(path))
            || !selection
                .repositories
                .iter()
                .all(|repo| repo.path.is_absolute() && valid_ref_namespace(&repo.default_ref))
        {
            return Err(INVALID);
        }
        Ok(selection)
    }
}

fn valid_email(email: &str) -> bool {
    email.len() <= 254
        && email
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'<' | b'>' | b'"'))
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && !domain.is_empty() && !domain.contains('@')
        })
}

fn valid_ref_namespace(name: &str) -> bool {
    name.len() <= 256 && (name.starts_with("refs/heads/") || name.starts_with("refs/remotes/"))
}

fn preview(path: &Path, options: &ActivityPreviewOptions) -> Result<(), Error> {
    let selection = Selection::read(path)?;
    report(
        &git::measure(&selection, options.explain_unclassified)?,
        "",
        options.chart_preview,
    )
}

fn report(totals: &LineCounts, scope: &str, chart_preview: bool) -> Result<(), Error> {
    let limit = |_| Error::Activity("activity exceeds its numeric limit");
    let shares = totals.language_percentages().map_err(limit)?;
    let mut report = String::from(
        "My coding activity by language — All time (local preview)\n\nShare of lines I added or removed by language in the selected repositories' default-branch histories. Measures editing activity, not time or effort.\n\n",
    );
    report.push_str(scope);
    if !scope.is_empty() {
        report.push_str("\n\n");
    }
    if shares.is_empty() {
        report.push_str("No eligible authored lines changed.\n");
    } else {
        for row in shares {
            writeln!(report, "{}  {}%", row.language.label(), row.percent)
                .map_err(|_| Error::Output)?;
        }
    }
    if let Some(detail) = totals.unclassified_percentages().map_err(limit)? {
        report.push_str(
            "\nUnclassified breakdown (share of unclassified lines only; local diagnostic)\n",
        );
        if detail.is_empty() {
            report.push_str("No eligible unclassified lines changed.\n");
        } else {
            for (label, percent) in detail {
                writeln!(report, "{label}  {percent}%").map_err(|_| Error::Output)?;
            }
        }
    }
    if chart_preview {
        match totals.chart_summary().map_err(limit)? {
            Some(summary) => chart::preview(&summary, &mut report)?,
            None => report
                .push_str("\nNo chart created: no eligible recognized-language lines changed.\n"),
        }
    }
    report.push_str(
        "\nNothing was published. Rounded shares can still reveal information about your work.\n",
    );
    write_stdout(report.as_bytes())
}
