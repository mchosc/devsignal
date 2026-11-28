//! Private preview staging and explicit export of reviewed, rounded summary bytes.

use std::{
    fmt::Write as _,
    fs::{self, DirBuilder, File},
    io::{self, Read, Write as _},
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::Path,
};

use devsignal_core::activity_summary::{ActivitySummary, MAX_SUMMARY_BYTES};
use devsignal_render::activity_chart;
use rustix::{
    fs::{Mode, OFlags, open},
    process::geteuid,
};
use sha2::{Digest, Sha256};

use crate::{ActivityChartCommand, Error, write_stdout};

const INVALID: Error = Error::Input("invalid activity summary; see the activity guide");
const STAGING: Error =
    Error::Path("chart preview requires a trusted checkout and unlinked .devsignal directory");
const OUTPUT_PARENT: Error = Error::Path(
    "summary output requires an existing, trusted directory not writable by other users",
);
const WRITE: Error = Error::Write("could not write the activity chart preview");

pub(super) fn run(command: ActivityChartCommand) -> Result<(), Error> {
    match command {
        ActivityChartCommand::Export {
            draft,
            approve,
            out,
        } => export(&draft, &approve, &out),
        ActivityChartCommand::Render { summary } => {
            let bytes = read(&summary)?;
            let summary = ActivitySummary::parse(&bytes).ok_or(INVALID)?;
            write_stdout(&svg(&summary)?)
        }
    }
}

pub(super) fn preview(summary: &ActivitySummary, report: &mut String) -> Result<(), Error> {
    let bytes = encode(summary)?;
    let image = svg(summary)?;
    let base = Path::new(".devsignal");
    if !trusted_directory(Path::new("."), false) {
        return Err(STAGING);
    }
    match DirBuilder::new().mode(0o700).create(base) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(STAGING),
    }
    if !trusted_directory(base, false) {
        return Err(STAGING);
    }
    let directory = tempfile::Builder::new()
        .prefix("activity-chart-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir_in(base)
        .map_err(|_| WRITE)?;
    let leaf = directory
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(WRITE)?;
    let display = format!(".devsignal/{leaf}");
    fs::write(directory.path().join("chart.svg"), image).map_err(|_| WRITE)?;
    fs::write(directory.path().join("summary.draft.json"), &bytes).map_err(|_| WRITE)?;
    writeln!(report, "\nChart preview: {display}/chart.svg\nSummary draft: {display}/summary.draft.json\nApproval SHA-256: {}", digest(&bytes))
        .map_err(|_| Error::Output)?;
    let _ = directory.keep();
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, Error> {
    let fd = open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|_| INVALID)?;
    let file = File::from(fd);
    if !file.metadata().map_err(|_| INVALID)?.is_file() {
        return Err(INVALID);
    }
    let mut bytes = Vec::new();
    file.take((MAX_SUMMARY_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() > MAX_SUMMARY_BYTES {
        return Err(INVALID);
    }
    Ok(bytes)
}

fn export(draft: &Path, approval: &str, out: &Path) -> Result<(), Error> {
    let bytes = read(draft)?;
    let summary = ActivitySummary::parse(&bytes).ok_or(INVALID)?;
    if bytes != encode(&summary)? {
        return Err(INVALID);
    }
    if digest(&bytes) != approval {
        return Err(Error::Input(
            "approval SHA-256 does not match the draft; review the preview again",
        ));
    }
    let name = out
        .file_name()
        .ok_or(Error::Path("summary output needs a new filename"))?;
    if !out
        .as_os_str()
        .as_encoded_bytes()
        .ends_with(name.as_encoded_bytes())
    {
        return Err(Error::Path("summary output needs a new filename"));
    }
    let parent = out
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = parent.canonicalize().map_err(|_| OUTPUT_PARENT)?;
    if !parent
        .ancestors()
        .enumerate()
        .all(|(depth, ancestor)| trusted_directory(ancestor, depth > 0))
    {
        return Err(OUTPUT_PARENT);
    }
    let failure = || {
        Error::Write("could not create a new summary file; export never replaces an existing path")
    };
    let mut staged = tempfile::NamedTempFile::new_in(&parent).map_err(|_| failure())?;
    staged.write_all(&bytes).map_err(|_| failure())?;
    staged
        .persist_noclobber(parent.join(name))
        .map_err(|_| failure())?;
    write_stdout(b"Exported the reviewed activity summary. Nothing was uploaded.\n")
}

fn trusted_directory(path: &Path, sticky_ancestor: bool) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| {
        let mode = metadata.mode();
        metadata.is_dir()
            && (metadata.uid() == geteuid().as_raw() || metadata.uid() == 0)
            // A sticky ancestor (for example /tmp) protects its checked child from other owners.
            && (mode & 0o022 == 0 || (sticky_ancestor && mode & 0o1000 != 0))
    })
}

fn encode(summary: &ActivitySummary) -> Result<Vec<u8>, Error> {
    summary
        .canonical_bytes()
        .map_err(|_| Error::Render("could not encode activity summary"))
}

fn svg(summary: &ActivitySummary) -> Result<Vec<u8>, Error> {
    activity_chart(summary).map_err(|_| Error::Render("could not render activity chart"))
}

fn digest(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}
