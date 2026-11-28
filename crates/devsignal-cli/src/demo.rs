//! Local staging for the deterministic synthetic demo, not a publication gate.

use std::{
    collections::BTreeSet,
    env,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use devsignal_core::{
    config::safe_output_path,
    demo::{DemoCase, load_demo},
};
use devsignal_render::{ArtifactSet, MANIFEST_PATH, PREVIEW_PATH, render_demo};

use crate::{Error, files::guarded_exists};

const SAFE_STAGING: &str = "use an unlinked .devsignal/<name> staging directory";
const INVALID_BUNDLE: Error = Error::Render("directory is not an unchanged synthetic demo bundle");
const WRITE_BUNDLE: Error =
    Error::Write("could not finish writing the demo; retry in a fresh empty staging directory");

pub fn build(path: &Path) -> Result<(), Error> {
    let stage = Stage::new(path)?;
    let files = artifacts()?;
    if !stage.ready(true)? {
        return Err(WRITE_BUNDLE);
    }
    let mut entries = fs::read_dir(&stage.root).map_err(|_| WRITE_BUNDLE)?;
    if entries
        .next()
        .transpose()
        .map_err(|_| WRITE_BUNDLE)?
        .is_some()
    {
        return Err(Error::Path(
            "demo output must use a new or empty staging directory",
        ));
    }
    for parent in parents(&files).into_iter().filter(|name| !name.is_empty()) {
        let directory = stage.root.join(parent);
        if !stage.ready(false)? || is_directory(&directory)? {
            return Err(WRITE_BUNDLE);
        }
        fs::create_dir(directory).map_err(|_| WRITE_BUNDLE)?;
    }
    for (relative, bytes) in files
        .files()
        .iter()
        .filter(|(name, _)| name.as_str() != MANIFEST_PATH)
    {
        stage.write(relative, bytes)?;
    }
    let manifest = files.files().get(MANIFEST_PATH).ok_or(INVALID_BUNDLE)?;
    stage.write(MANIFEST_PATH, manifest)?;
    stage.verify(&files)
}

pub fn check(path: &Path) -> Result<PathBuf, Error> {
    let stage = Stage::new(path)?;
    stage.verify(&artifacts()?)?;
    Ok(stage.root.join(PREVIEW_PATH))
}

fn artifacts() -> Result<ArtifactSet, Error> {
    let demo =
        load_demo(DemoCase::Rich).map_err(|_| Error::Render("bundled demo input is invalid"))?;
    render_demo(&demo).map_err(|_| Error::Render("could not render the synthetic demo"))
}

struct Stage {
    base: PathBuf,
    root: PathBuf,
}

impl Stage {
    fn new(path: &Path) -> Result<Self, Error> {
        let name = path
            .as_os_str()
            .to_str()
            .and_then(|path| path.strip_prefix(".devsignal/"))
            .filter(|name| !name.contains('/') && safe_output_path(name))
            .ok_or(Error::Path(SAFE_STAGING))?;
        let base = env::current_dir()
            .map_err(|_| Error::Path(SAFE_STAGING))?
            .join(".devsignal");
        let root = base.join(name);
        Ok(Self { base, root })
    }

    // shortcut: metadata checks narrow filesystem races, but this is not a race-safe publisher.
    fn ready(&self, create: bool) -> Result<bool, Error> {
        for part in [&self.base, &self.root] {
            if !is_directory(part)? {
                if !create {
                    return Ok(false);
                }
                fs::create_dir(part).map_err(|_| WRITE_BUNDLE)?;
            }
        }
        Ok(true)
    }

    fn write(&self, relative: &str, bytes: &[u8]) -> Result<(), Error> {
        if !self.ready(false)? || guarded_exists(&self.root, relative, false, SAFE_STAGING)? {
            return Err(WRITE_BUNDLE);
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(self.root.join(relative))
            .map_err(|_| WRITE_BUNDLE)?;
        file.write_all(bytes).map_err(|_| WRITE_BUNDLE)
    }

    fn verify(&self, expected: &ArtifactSet) -> Result<(), Error> {
        if !self.ready(false)? {
            return Err(INVALID_BUNDLE);
        }
        let dirs = parents(expected);
        let files = expected.files();
        for &relative in &dirs {
            if !relative.is_empty()
                && !guarded_exists(&self.root, relative, true, SAFE_STAGING)
                    .map_err(|_| INVALID_BUNDLE)?
            {
                return Err(INVALID_BUNDLE);
            }
            let entries = fs::read_dir(self.root.join(relative)).map_err(|_| INVALID_BUNDLE)?;
            for entry in entries {
                let entry = entry.map_err(|_| INVALID_BUNDLE)?;
                let name = entry
                    .file_name()
                    .into_string()
                    .map_err(|_| INVALID_BUNDLE)?;
                let path = if relative.is_empty() {
                    name
                } else {
                    format!("{relative}/{name}")
                };
                let kind = entry.file_type().map_err(|_| INVALID_BUNDLE)?;
                if !(kind.is_dir() && dirs.contains(path.as_str())
                    || kind.is_file() && files.contains_key(&path))
                {
                    return Err(INVALID_BUNDLE);
                }
            }
        }
        for (relative, bytes) in files {
            if !self.ready(false)?
                || !guarded_exists(&self.root, relative, false, SAFE_STAGING)
                    .map_err(|_| INVALID_BUNDLE)?
            {
                return Err(INVALID_BUNDLE);
            }
            let file = File::open(self.root.join(relative)).map_err(|_| INVALID_BUNDLE)?;
            let metadata = file.metadata().map_err(|_| INVALID_BUNDLE)?;
            if !metadata.is_file() || metadata.len() != bytes.len() as u64 {
                return Err(INVALID_BUNDLE);
            }
            let mut read = Vec::with_capacity(bytes.len());
            file.take(bytes.len() as u64 + 1)
                .read_to_end(&mut read)
                .map_err(|_| INVALID_BUNDLE)?;
            if read != *bytes {
                return Err(INVALID_BUNDLE);
            }
        }
        Ok(())
    }
}

fn is_directory(path: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        _ => Err(Error::Path(SAFE_STAGING)),
    }
}

fn parents(artifacts: &ArtifactSet) -> BTreeSet<&str> {
    let mut parents = BTreeSet::from([""]);
    for path in artifacts.files().keys() {
        let mut relative = path.as_str();
        while let Some((parent, _)) = relative.rsplit_once('/') {
            parents.insert(parent);
            relative = parent;
        }
    }
    parents
}
