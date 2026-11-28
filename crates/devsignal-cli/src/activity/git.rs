use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs,
    io::Read,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use devsignal_core::activity::LineCounts;

use crate::Error;

use super::{INVALID, Selection};

mod diff;

const MAX_STDOUT: usize = 32 * 1024 * 1024;
const MAX_LISTED_COMMITS: usize = 100_000;
const MAX_ANALYZED_COMMITS: usize = 30_000;
const HISTORY: Error = Error::Activity("could not read complete local Git history");
const BUDGET: Error = Error::ActivityLimit("activity exceeded its local size or commit limit");
const DEADLINE: Error =
    Error::ActivityLimit("the activity scan hit its time limit; reduce the scope and retry");
const CANCELLED: Error = Error::ActivityLimit("activity scan cancelled");
const LAYOUT: Error =
    Error::Activity("use a full local clone with its own .git and object directories");

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ObjectFormat {
    Sha1,
    Sha256,
}

impl ObjectFormat {
    fn name(self) -> &'static str {
        match self {
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
        }
    }
    fn require_oid(self, bytes: &[u8]) -> Result<&str, Error> {
        let size = match self {
            Self::Sha1 => 40,
            Self::Sha256 => 64,
        };
        if bytes.len() != size
            || !bytes
                .iter()
                .all(|&b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        {
            return Err(HISTORY);
        }
        std::str::from_utf8(bytes).map_err(|_| HISTORY)
    }
}

pub(super) fn measure(
    selection: &Selection,
    explain_unclassified: bool,
) -> Result<LineCounts, Error> {
    let deadline = Instant::now() + Duration::from_secs(300);
    let repositories = selection
        .repositories
        .iter()
        .map(|repo| repo.path.canonicalize().map_err(|_| LAYOUT))
        .collect::<Result<Vec<_>, _>>()?;
    let temp_root = env::temp_dir().canonicalize().map_err(|_| HISTORY)?;
    if repositories.iter().any(|root| temp_root.starts_with(root)) {
        return Err(LAYOUT);
    }
    let temp = tempfile::tempdir_in(temp_root).map_err(|_| HISTORY)?;
    let git = Git {
        cwd: temp.path(),
        deadline,
        cancel: None,
    };
    git.run(None, None, &["--version"])
        .map_err(|_| Error::Activity("Git with --no-lazy-fetch support is required"))?;
    let authors = selection.authors.iter().cloned().collect();
    let mut measurement =
        Measurement::new(&authors, &selection.exclude_paths, explain_unclassified);

    for (index, (repo, root)) in selection.repositories.iter().zip(repositories).enumerate() {
        let source = open_layout(&root)?;
        git.run(None, None, &["check-ref-format", &repo.default_ref])
            .map_err(|_| INVALID)?;
        let meta = |args: &[&str]| git.run(Some(&source), None, args);
        match meta(&["rev-parse", "--is-shallow-repository"])?.as_slice() {
            b"false\n" => {}
            b"true\n" => {
                return Err(Error::Activity(
                    "selected history is shallow; use a full local clone",
                ));
            }
            _ => return Err(HISTORY),
        }
        let format = match meta(&["rev-parse", "--show-object-format"])?.as_slice() {
            b"sha1\n" => ObjectFormat::Sha1,
            b"sha256\n" => ObjectFormat::Sha256,
            _ => return Err(HISTORY),
        };
        let input = format!("{}^{{commit}}", repo.default_ref);
        let resolved = meta(&["rev-parse", "--verify", "--end-of-options", &input])?;
        let tip = format.require_oid(resolved.strip_suffix(b"\n").ok_or(HISTORY)?)?;
        let scratch = temp.path().join(format!("repo-{index}.git"));
        let scratch_arg = scratch.to_str().ok_or(HISTORY)?;
        let object_format = format!("--object-format={}", format.name());
        git.run(
            None,
            None,
            &[
                "init",
                "--bare",
                "--quiet",
                "--template=",
                &object_format,
                scratch_arg,
            ],
        )?;
        let objects = source.join("objects");
        let inspect = |args: &[&str]| git.run(Some(&scratch), Some(&objects), args);

        measurement.walk(format, tip, deadline, inspect)?;
    }
    if Instant::now() >= deadline {
        return Err(DEADLINE);
    }
    Ok(measurement.totals)
}

pub(super) struct Measurement<'a> {
    authors: BTreeSet<&'a [u8]>,
    exclusions: &'a [String],
    measured: BTreeSet<(ObjectFormat, String)>,
    pub(super) totals: LineCounts,
}

impl<'a> Measurement<'a> {
    pub(super) fn new(
        authors: &'a BTreeSet<String>,
        exclusions: &'a [String],
        explain_unclassified: bool,
    ) -> Self {
        Self {
            authors: authors.iter().map(|author| author.as_bytes()).collect(),
            exclusions,
            measured: BTreeSet::new(),
            totals: LineCounts::new(explain_unclassified),
        }
    }

    fn walk(
        &mut self,
        format: ObjectFormat,
        tip: &str,
        deadline: Instant,
        inspect: impl Fn(&[&str]) -> Result<Vec<u8>, Error>,
    ) -> Result<(), Error> {
        // Check reachable objects before reporting even if none of the authored commits use them.
        let reachability = inspect(&[
            "rev-list",
            "--objects",
            "--no-object-names",
            "--missing=error",
            tip,
            "--",
        ])?;
        for oid in terminated(&reachability, b'\n')?.split(|&b| b == b'\n') {
            format.require_oid(oid)?;
        }
        let history = inspect(&[
            "log",
            "-z",
            "--no-merges",
            "--no-notes",
            "--no-show-signature",
            "--format=%H%x00%ae",
            "--max-count=100001",
            tip,
            "--",
        ])?;
        if history.is_empty() {
            return Ok(());
        }
        let mut fields = terminated(&history, 0)?.split(|&b| b == 0);
        let mut listed = 0;
        while let Some(oid) = fields.next() {
            if Instant::now() >= deadline {
                return Err(DEADLINE);
            }
            if listed == MAX_LISTED_COMMITS {
                return Err(BUDGET);
            }
            listed += 1;
            let oid = format.require_oid(oid)?;
            let author = fields.next().ok_or(HISTORY)?;
            if !self.authors.contains(author) || !self.measured.insert((format, oid.to_owned())) {
                continue;
            }
            if self.measured.len() > MAX_ANALYZED_COMMITS {
                return Err(BUDGET);
            }
            let changes = inspect(&[
                "diff-tree",
                "-r",
                "--root",
                "--no-commit-id",
                "--no-ext-diff",
                "--no-textconv",
                "--ignore-submodules=all",
                "--raw",
                "--numstat",
                "-z",
                "-M",
                "-l1000",
                "--diff-algorithm=myers",
                oid,
                "--",
            ])?;
            diff::accumulate(&changes, format, self.exclusions, &mut self.totals)?;
        }
        if Instant::now() >= deadline {
            return Err(DEADLINE);
        }
        Ok(())
    }
}

fn open_layout(root: &Path) -> Result<PathBuf, Error> {
    let git = root.join(".git");
    let objects = git.join("objects");
    for directory in [&git, &objects, &objects.join("info"), &objects.join("pack")] {
        if !fs::symlink_metadata(directory)
            .map_err(|_| LAYOUT)?
            .is_dir()
        {
            return Err(LAYOUT);
        }
    }
    for unsupported in [
        "commondir",
        "info/grafts",
        "objects/info/alternates",
        "objects/info/http-alternates",
    ] {
        match fs::symlink_metadata(git.join(unsupported)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err(LAYOUT),
        }
    }
    for entry in fs::read_dir(objects.join("pack")).map_err(|_| LAYOUT)? {
        let entry = entry.map_err(|_| LAYOUT)?;
        if entry
            .path()
            .extension()
            .is_some_and(|ext| ext == "promisor")
        {
            return Err(LAYOUT);
        }
    }
    Ok(git)
}

fn terminated(bytes: &[u8], end: u8) -> Result<&[u8], Error> {
    bytes.strip_suffix(&[end]).ok_or(HISTORY)
}

pub(super) struct Git<'a> {
    pub(super) cwd: &'a Path,
    pub(super) deadline: Instant,
    pub(super) cancel: Option<&'a AtomicBool>,
}

impl Git<'_> {
    pub(super) fn run(
        &self,
        git_dir: Option<&Path>,
        objects: Option<&Path>,
        args: &[&str],
    ) -> Result<Vec<u8>, Error> {
        let mut command = self.command(git_dir);
        if let Some(objects) = objects {
            command.env("GIT_OBJECT_DIRECTORY", objects);
        }
        collect_child(command.args(args), self.deadline, MAX_STDOUT, self.cancel)
    }

    pub(super) fn network(&self, git_dir: &Path, args: &[&str]) -> Result<Vec<u8>, Error> {
        let mut command = self.command(Some(git_dir));
        super::github::credential_context(&mut command, "DEVSIGNAL_GH_HOME");
        // Give libcurl an isolated HOME; only gh needs the real credential-store context.
        command.env("HOME", self.cwd).env("GIT_ALLOW_PROTOCOL", "https").args([
            "-c",
            "http.followRedirects=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "credential.helper=",
            "-c",
            "credential.helper=!f() { if [ -n \"$DEVSIGNAL_GH_HOME\" ]; then HOME=$DEVSIGNAL_GH_HOME; export HOME; else unset HOME; fi; exec gh auth git-credential \"$@\"; }; f",
        ]);
        collect_child(command.args(args), self.deadline, MAX_STDOUT, self.cancel)
    }

    pub(super) fn measure_remote(
        &self,
        git_dir: &Path,
        measure: &mut Measurement<'_>,
    ) -> Result<(), Error> {
        let inspect = |args: &[&str]| self.run(Some(git_dir), None, args);
        if inspect(&["rev-parse", "--is-shallow-repository"])? != b"false\n" {
            return Err(HISTORY);
        }
        let tip = inspect(&[
            "rev-parse",
            "--verify",
            "--end-of-options",
            "refs/heads/devsignal-preview^{commit}",
        ])?;
        let format = ObjectFormat::Sha1;
        let tip = format.require_oid(terminated(&tip, b'\n')?)?;
        measure.walk(format, tip, self.deadline, inspect)
    }

    fn command(&self, git_dir: Option<&Path>) -> Command {
        let mut command = Command::new("git");
        command
            .current_dir(self.cwd)
            .env_clear()
            .env("PATH", absolute_path())
            .env("LC_ALL", "C")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_ATTR_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_ALLOW_PROTOCOL", "")
            .args(["--no-pager", "--no-lazy-fetch", "--no-replace-objects"]);
        if let Some(dir) = git_dir {
            let mut arg = OsString::from("--git-dir=");
            arg.push(dir);
            command.arg(arg);
        }
        command
    }
}

pub(super) fn absolute_path() -> OsString {
    let path = env::var_os("PATH").unwrap_or_else(|| OsString::from("/usr/bin:/bin"));
    env::join_paths(
        env::split_paths(&path)
            .filter(|part| part.is_absolute())
            .chain([PathBuf::from("/usr/bin"), PathBuf::from("/bin")]),
    )
    .unwrap_or_else(|_| OsString::from("/usr/bin:/bin"))
}

pub(super) fn collect(
    command: &mut Command,
    deadline: Instant,
    cap: usize,
) -> Result<Vec<u8>, Error> {
    collect_child(command, deadline, cap, None)
}

fn collect_child(
    command: &mut Command,
    deadline: Instant,
    cap: usize,
    cancel: Option<&AtomicBool>,
) -> Result<Vec<u8>, Error> {
    check_wait(deadline, cancel)?;
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| HISTORY)?;
    let Some(stdout) = child.stdout.take() else {
        return stop(child, HISTORY);
    };
    let (send, receive) = mpsc::sync_channel(1);
    let reader = thread::Builder::new().spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout
            .take(cap as u64 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = send.send(result);
    });
    let Ok(reader) = reader else {
        return stop(child, HISTORY);
    };
    let result = loop {
        if let Err(error) = check_wait(deadline, cancel) {
            break stop(child, error);
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        let interval = if cancel.is_some() {
            remaining.min(Duration::from_millis(100))
        } else {
            remaining
        };
        match receive.recv_timeout(interval) {
            Ok(Ok(bytes)) if bytes.len() <= cap => {
                break wait(child, deadline, cancel).map(|()| bytes);
            }
            Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Disconnected) => break stop(child, HISTORY),
            Ok(Ok(_)) => break stop(child, BUDGET),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    let _ = reader.join();
    result
}

fn check_wait(deadline: Instant, cancel: Option<&AtomicBool>) -> Result<(), Error> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
        return Err(CANCELLED);
    }
    if Instant::now() >= deadline {
        return Err(DEADLINE);
    }
    Ok(())
}

fn wait(mut child: Child, deadline: Instant, cancel: Option<&AtomicBool>) -> Result<(), Error> {
    loop {
        if let Err(error) = check_wait(deadline, cancel) {
            return stop(child, error);
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err(HISTORY),
            Err(_) => return stop(child, HISTORY),
            Ok(None) => thread::sleep(Duration::from_millis(2)),
        }
    }
}

fn stop<T>(mut child: Child, error: Error) -> Result<T, Error> {
    if let Some(pid) = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    let _ = child.kill();
    let _ = child.wait();
    Err(error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_output_limit_accepts_exact_cap_and_rejects_any_extra_bytes() {
        assert!(
            matches!(collect(Command::new("/bin/echo").arg("abc"), Instant::now() + Duration::from_secs(5), 4), Ok(bytes) if bytes == b"abc\n")
        );
        assert!(
            matches!(collect(Command::new("/bin/echo").arg("abc"), Instant::now() + Duration::from_secs(5), 3), Err(Error::ActivityLimit(message)) if message.contains("limit"))
        );
    }

    #[test]
    fn deadline_cancels_descendants_that_keep_stdout_open() {
        let start = Instant::now();
        assert!(
            matches!(collect(Command::new("/bin/sh").args(["-c", "/bin/sleep 10 & wait"]), start + Duration::from_millis(100), 4096), Err(Error::ActivityLimit(message)) if message.contains("time limit"))
        );
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn expired_and_running_children_do_not_block_completion() {
        let start = Instant::now();
        assert!(
            matches!(collect(Command::new("/bin/sleep").arg("3"), start + Duration::from_millis(100), 4096), Err(Error::ActivityLimit(message)) if message.contains("time limit"))
        );
        assert!(start.elapsed() < Duration::from_secs(2));
        assert!(
            matches!(collect(&mut Command::new("/bin/false"), Instant::now(), 4096), Err(Error::ActivityLimit(message)) if message.contains("limit"))
        );
    }
}
