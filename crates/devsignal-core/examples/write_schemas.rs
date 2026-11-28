use devsignal_core::schema::{config_v1, snapshot_v1};
use std::{
    env,
    error::Error,
    fs,
    io::{ErrorKind, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const CONFIG: &str = "config-v1.schema.json";
const SNAPSHOT: &str = "snapshot-v1.schema.json";

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args_os().skip(1);
    let Some(dir) = args.next().filter(|_| args.next().is_none()) else {
        return Err("usage: write_schemas <existing output directory>".into());
    };
    write_schemas(Path::new(&dir))
}

fn write_schemas(dir: &Path) -> Result<(), Box<dyn Error>> {
    let dir = dir.canonicalize()?;
    if !dir.is_dir() {
        return Err("expected an existing output directory".into());
    }
    let destinations = [CONFIG, SNAPSHOT].map(|name| dir.join(name));
    for path in &destinations {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => {
                return Err(format!(
                    "schema destination must be a regular file: {}",
                    path.display()
                )
                .into());
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }

    let [config, snapshot] = [config_v1(), snapshot_v1()].map(|schema| -> serde_json::Result<_> {
        let mut bytes = serde_json::to_vec_pretty(&schema)?;
        bytes.push(b'\n');
        Ok(bytes)
    });
    // Replace each destination entry instead of truncating a possibly hard-linked file.
    for (path, bytes) in destinations.into_iter().zip([config?, snapshot?]) {
        let mut temp = NamedTempFile::new_in(&dir)?;
        temp.write_all(&bytes)?;
        temp.persist(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn rejects_second_destination_symlink_before_writing_either_file() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("schemas");
        fs::create_dir(&dir).unwrap();
        let config = dir.join(CONFIG);
        let snapshot = dir.join(SNAPSHOT);
        let sentinel = root.path().join("sentinel");
        fs::write(&config, b"existing config").unwrap();
        fs::write(&sentinel, b"sentinel contents").unwrap();
        std::os::unix::fs::symlink(&sentinel, &snapshot).unwrap();

        let result = write_schemas(&dir);

        assert!(
            fs::read(&sentinel).unwrap() == b"sentinel contents",
            "symlink target was overwritten"
        );
        assert!(
            fs::read(&config).unwrap() == b"existing config",
            "first schema changed before refusal"
        );
        assert_eq!(fs::read_link(&snapshot).unwrap(), sentinel);
        assert!(result.is_err());
    }

    #[test]
    fn rejects_second_destination_directory_before_updating_first_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join(CONFIG);
        let snapshot = dir.path().join(SNAPSHOT);
        fs::write(&config, b"existing config").unwrap();
        fs::create_dir(&snapshot).unwrap();

        assert!(write_schemas(dir.path()).is_err());
        assert!(
            fs::read(&config).unwrap() == b"existing config",
            "first schema changed before refusal"
        );
        assert!(snapshot.is_dir());
    }

    #[test]
    fn updates_both_existing_regular_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(CONFIG), b"old config").unwrap();
        fs::write(dir.path().join(SNAPSHOT), b"old snapshot").unwrap();

        write_schemas(dir.path()).unwrap();

        for (filename, schema) in [(CONFIG, config_v1()), (SNAPSHOT, snapshot_v1())] {
            let mut expected = serde_json::to_vec_pretty(&schema).unwrap();
            expected.push(b'\n');
            assert_eq!(fs::read(dir.path().join(filename)).unwrap(), expected);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
    }

    #[test]
    fn replacing_a_hard_link_preserves_its_other_name() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("schemas");
        fs::create_dir(&dir).unwrap();
        let sentinel = root.path().join("sentinel");
        let config = dir.join(CONFIG);
        fs::write(&sentinel, b"sentinel contents").unwrap();
        fs::hard_link(&sentinel, &config).unwrap();

        write_schemas(&dir).unwrap();

        assert!(
            fs::read(&sentinel).unwrap() == b"sentinel contents",
            "hard-linked sibling was overwritten"
        );
        let value: serde_json::Value = serde_json::from_slice(&fs::read(&config).unwrap()).unwrap();
        assert_eq!(value, serde_json::to_value(config_v1()).unwrap());
    }
}
