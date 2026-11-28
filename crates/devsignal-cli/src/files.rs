use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

use devsignal_core::config::{Config, Output, output_paths_overlap, safe_output_path};

use crate::Error;

const CONFIG: &str = "config path must identify a regular file under an existing parent";
const INIT_PARENT: &str =
    "init requires a clean relative config path with an existing, unlinked parent";
const TEMPLATE: &str = "profile template path must identify a regular file without symlinks";
const ASSETS: &str = "managed assets path must identify a directory without symlinks";
const INCOMPLETE: &str = "initialization incomplete; could not finish writing starter files";
const CONFIG_LIMIT: usize = 128 * 1024;

pub(crate) fn init(
    selected: &Path,
    output: &Output,
    starter: &str,
    template: &str,
) -> Result<(), Error> {
    if !selected.to_str().is_some_and(safe_output_path) {
        return Err(Error::Path(INIT_PARENT));
    }
    check_init_parent(selected)?;
    let (root, name) = config_location(selected)?;
    check_overlap(name, output)?;
    if guarded_exists(&root, name, false, CONFIG)?
        || guarded_exists(&root, &output.profile_template, false, TEMPLATE)?
    {
        return Err(Error::Path(
            "init will not replace an existing config or profile template",
        ));
    }
    guarded_exists(&root, &output.managed_assets, true, ASSETS)?;

    check_init_parent(selected)?;
    create_template_parent(&root, &output.profile_template)?;
    check_init_parent(selected)?;
    write_new(&root, name, starter, "could not create a new config file")?;
    check_init_parent(selected).map_err(|_| Error::Path(INCOMPLETE))?;
    write_new(&root, &output.profile_template, template, INCOMPLETE)
}

pub(crate) fn validate(selected: &Path) -> Result<(), Error> {
    let (root, name) = config_location(selected)?;
    if !guarded_exists(&root, name, false, CONFIG)? {
        return Err(Error::Path(CONFIG));
    }
    let file = File::open(root.join(name)).map_err(|_| Error::Path(CONFIG))?;
    if !file.metadata().map_err(|_| Error::Path(CONFIG))?.is_file() {
        return Err(Error::Path(CONFIG));
    }
    let mut bytes = Vec::new();
    file.take((CONFIG_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Path("could not read config file"))?;
    if bytes.len() > CONFIG_LIMIT {
        return Err(Error::Input("config exceeds 128 KiB"));
    }
    let text = String::from_utf8(bytes).map_err(|_| Error::Input("config must be valid UTF-8"))?;
    let config = Config::parse(&text)?;
    let output = &config.output;
    check_overlap(name, output)?;
    if !guarded_exists(&root, &output.profile_template, false, TEMPLATE)? && output.readme {
        return Err(Error::Path(
            "profile template is required when README output is enabled",
        ));
    }
    guarded_exists(&root, &output.managed_assets, true, ASSETS)?;
    Ok(())
}

fn config_parent(selected: &Path) -> &Path {
    selected
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn config_location(selected: &Path) -> Result<(PathBuf, &str), Error> {
    let name = selected
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| safe_output_path(name))
        .ok_or(Error::Path(CONFIG))?;
    // Path::file_name normalizes away trailing separators and dot components.
    if !selected
        .as_os_str()
        .as_encoded_bytes()
        .ends_with(name.as_bytes())
    {
        return Err(Error::Path(CONFIG));
    }
    if output_paths_overlap(name, "README.md") {
        return Err(Error::Path("config path must not overlap README.md"));
    }
    let root = config_parent(selected)
        .canonicalize()
        .map_err(|_| Error::Path(CONFIG))?;
    Ok((root, name))
}

fn check_init_parent(selected: &Path) -> Result<(), Error> {
    let parent = config_parent(selected);
    if parent != Path::new(".")
        && !guarded_exists(
            Path::new("."),
            parent.to_str().ok_or(Error::Path(INIT_PARENT))?,
            true,
            INIT_PARENT,
        )?
    {
        return Err(Error::Path(INIT_PARENT));
    }
    Ok(())
}

fn check_overlap(name: &str, output: &Output) -> Result<(), Error> {
    if output_paths_overlap(name, &output.profile_template)
        || output_paths_overlap(name, &output.managed_assets)
    {
        return Err(Error::Path(
            "config path must not overlap the template or managed assets",
        ));
    }
    Ok(())
}

// shortcut: metadata checks narrow races, but a production exporter needs race-safe path operations.
pub(crate) fn guarded_exists(
    root: &Path,
    relative: &str,
    directory: bool,
    context: &'static str,
) -> Result<bool, Error> {
    if !node_exists(root, true, context)? {
        return Err(Error::Path(context));
    }
    let mut path = root.to_owned();
    let mut parts = relative.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        if !node_exists(&path, directory || parts.peek().is_some(), context)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn node_exists(path: &Path, directory: bool, context: &'static str) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(meta)
            if if directory {
                meta.is_dir()
            } else {
                meta.is_file()
            } =>
        {
            Ok(true)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        _ => Err(Error::Path(context)),
    }
}

fn create_template_parent(root: &Path, relative: &str) -> Result<(), Error> {
    let Some((parent, _)) = relative.rsplit_once('/') else {
        return Ok(());
    };
    if !node_exists(root, true, TEMPLATE)? {
        return Err(Error::Path(TEMPLATE));
    }
    let mut path = root.to_owned();
    for part in parent.split('/') {
        path.push(part);
        if !node_exists(&path, true, TEMPLATE)? {
            fs::create_dir(&path)
                .map_err(|_| Error::Path("could not create profile template directory"))?;
        }
    }
    Ok(())
}

fn write_new(root: &Path, relative: &str, text: &str, context: &'static str) -> Result<(), Error> {
    if guarded_exists(root, relative, false, context)? {
        return Err(Error::Path(context));
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(relative))
        .map_err(|_| Error::Path(context))?;
    file.write_all(text.as_bytes())
        .map_err(|_| Error::Path(INCOMPLETE))
}
