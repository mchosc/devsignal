use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{Parser, Subcommand, error::ErrorKind};
use devsignal_core::config::ConfigError;

#[cfg(unix)]
mod activity;
mod commands;
mod demo;
mod files;

#[derive(Parser)]
#[command(name = "devsignal", bin_name = "devsignal", version)]
struct Cli {
    #[arg(long, global = true, default_value = "devsignal.toml")]
    config: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Init {
        #[arg(long)]
        username: String,
        #[arg(long, default_value = "command-centre")]
        theme: String,
    },
    Validate,
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Generate the bundled, synthetic profile in a fresh local staging folder.
    Build {
        #[arg(long)]
        demo: bool,
        #[arg(long, default_value = "command-centre")]
        theme: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Validate an unchanged synthetic demo bundle.
    Check {
        #[arg(long)]
        input: PathBuf,
    },
    /// Print the file-based preview path after validating the bundle.
    Preview {
        #[arg(long)]
        input: PathBuf,
    },
    #[cfg(unix)]
    /// Inspect author-attributed coding activity locally; does not publish.
    Activity {
        #[command(subcommand)]
        command: ActivityCommand,
    },
    Doctor,
    Version,
}

#[cfg(unix)]
#[derive(Subcommand)]
enum ActivityCommand {
    /// Preview rounded shares from an explicitly selected set of local clones.
    Preview {
        #[arg(long)]
        selection: PathBuf,
        #[command(flatten)]
        options: ActivityPreviewOptions,
    },
    /// Preview activity from discoverable repos using an existing GitHub CLI sign-in.
    Github {
        /// List included repos locally without downloading history.
        #[arg(long, conflicts_with_all = ["explain_unclassified", "chart_preview"])]
        list: bool,
        /// Skip a repository before downloading its history (owner/repo; repeatable).
        #[arg(long)]
        exclude_repo: Vec<String>,
        /// Also analyze a public repo missing from account discovery (owner/repo).
        #[arg(long)]
        include_repo: Vec<String>,
        /// Skip every repository under an owner (repeatable).
        #[arg(long)]
        exclude_owner: Vec<String>,
        /// Skip private and internal repositories.
        #[arg(long)]
        exclude_private: bool,
        /// Count an additional exact commit author email (repeatable).
        #[arg(long)]
        author: Vec<String>,
        #[command(flatten)]
        options: ActivityPreviewOptions,
    },
    /// Export a reviewed activity summary or render it offline.
    Chart {
        #[command(subcommand)]
        command: ActivityChartCommand,
    },
}

#[cfg(unix)]
#[derive(clap::Args)]
struct ActivityPreviewOptions {
    /// Show which file categories contribute to Unclassified.
    #[arg(long)]
    explain_unclassified: bool,
    /// Write a private SVG preview and reviewable summary draft.
    #[arg(long)]
    chart_preview: bool,
}

#[cfg(unix)]
#[derive(Subcommand)]
enum ActivityChartCommand {
    /// Export the exact reviewed draft to a new summary JSON file.
    Export {
        #[arg(long)]
        draft: PathBuf,
        /// SHA-256 printed when the reviewed preview was created.
        #[arg(long)]
        approve: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Validate a rounded summary and print its chart SVG without GitHub access.
    Render {
        #[arg(long)]
        summary: PathBuf,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    Schema,
}

enum Error {
    Usage,
    Config(ConfigError),
    Input(&'static str),
    Path(&'static str),
    #[cfg(unix)]
    Activity(&'static str),
    #[cfg(unix)]
    ActivityLimit(&'static str),
    Render(&'static str),
    Write(&'static str),
    Output,
}

impl From<ConfigError> for Error {
    fn from(error: ConfigError) -> Self {
        Self::Config(error)
    }
}

fn main() -> ExitCode {
    let result = match Cli::try_parse() {
        Ok(cli) => commands::run(cli),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            write_stdout(error.to_string().as_bytes())
        }
        Err(_) => Err(Error::Usage),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let (status, message) = match error {
                Error::Usage => (
                    2,
                    "DS_USAGE: invalid or unsupported command or option; see --help".into(),
                ),
                Error::Config(error) => (2, format!("DS_CONFIG: {error}")),
                Error::Input(message) => (2, format!("DS_CONFIG: {message}")),
                Error::Path(message) => (2, format!("DS_PATH: {message}")),
                #[cfg(unix)]
                Error::Activity(message) | Error::ActivityLimit(message) => {
                    (5, format!("DS_ACTIVITY: {message}"))
                }
                Error::Render(message) => (6, format!("DS_RENDER: {message}")),
                Error::Write(message) => (7, format!("DS_WRITE: {message}")),
                Error::Output => (1, "DS_OUTPUT: could not write command output".into()),
            };
            let mut stderr = io::stderr().lock();
            let _ = writeln!(stderr, "{message}").and_then(|()| stderr.flush());
            ExitCode::from(status)
        }
    }
}

fn write_stdout(bytes: &[u8]) -> Result<(), Error> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(bytes)
        .and_then(|()| stdout.flush())
        .map_err(|_| Error::Output)
}
