use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::{Command, Output},
};

fn cli(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .current_dir(dir)
        .env_clear()
        .args(args)
        .output()
        .unwrap()
}

fn build(dir: &Path, target: &str) -> Output {
    cli(
        dir,
        &[
            "build",
            "--demo",
            "--theme",
            "command-centre",
            "--out",
            target,
        ],
    )
}

fn check(dir: &Path, target: &str) -> Output {
    cli(dir, &["check", "--input", target])
}

fn contents(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visit(root: &Path, dir: &Path, result: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                visit(root, &path, result);
            } else {
                result.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    fs::read(path).unwrap(),
                );
            }
        }
    }
    let mut result = BTreeMap::new();
    visit(root, root, &mut result);
    result
}

#[test]
fn build_check_and_preview_remain_local_and_byte_stable() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let first = build(dir, ".devsignal/demo-a");
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    assert!(build(dir, ".devsignal/demo-b").status.success());
    let a = dir.join(".devsignal/demo-a");
    let expected = contents(&a);
    assert_eq!(expected, contents(&dir.join(".devsignal/demo-b")));
    assert!(check(dir, ".devsignal/demo-a").status.success());
    let preview = cli(dir, &["preview", "--input", ".devsignal/demo-a"]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let preview_path = a.join("preview/index.html").canonicalize().unwrap();
    assert_eq!(
        String::from_utf8(preview.stdout).unwrap().trim_end(),
        preview_path.to_str().unwrap()
    );
    assert_eq!(expected, contents(&a));
    assert_eq!(build(dir, ".devsignal/demo-a").status.code(), Some(2));
    assert_eq!(expected, contents(&a));
    assert!(!dir.join("README.md").exists());
    assert!(!dir.join("assets").exists());
}

#[test]
fn a_forged_or_changed_bundle_can_neither_pass_nor_preview() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    for (index, file) in [
        "preview/index.html",
        "assets/devsignal/banner-dark.svg",
        "assets/devsignal/manifest.json",
        "unapproved.txt",
    ]
    .into_iter()
    .enumerate()
    {
        let target = format!(".devsignal/demo-{index}");
        assert!(build(dir, &target).status.success());
        fs::write(dir.join(&target).join(file), "unexpected data").unwrap();
        let damaged = contents(&dir.join(&target));
        assert_eq!(check(dir, &target).status.code(), Some(6));
        let preview = cli(dir, &["preview", "--input", &target]);
        assert_eq!(preview.status.code(), Some(6));
        assert!(preview.stdout.is_empty());
        assert_eq!(damaged, contents(&dir.join(&target)));
    }
}

#[test]
fn staging_rejects_unsafe_paths_and_preserves_nonempty_trees() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    for path in [
        ".",
        "./.devsignal/demo",
        ".devsignal",
        ".devsignal/../profile",
        ".devsignal/demo/sub",
        ".devsignal/.git",
        ".devsignal/a\\b",
        "/tmp/devsignal",
        ".devsignal/demo\u{200b}",
    ] {
        assert_eq!(build(dir, path).status.code(), Some(2), "{path}");
        assert_eq!(check(dir, path).status.code(), Some(2), "{path}");
    }
    assert!(!dir.join(".devsignal").exists());
    let empty = dir.join(".devsignal/empty");
    fs::create_dir_all(&empty).unwrap();
    fs::create_dir(dir.join(".devsignal/reserved")).unwrap();
    let marker = dir.join(".devsignal/reserved/README.md");
    fs::write(&marker, "unrelated user file").unwrap();
    assert_eq!(build(dir, ".devsignal/reserved").status.code(), Some(2));
    assert_eq!(fs::read_to_string(marker).unwrap(), "unrelated user file");
    assert_eq!(
        cli(dir, &["build", "--out", ".devsignal/empty"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        cli(
            dir,
            &[
                "build",
                "--demo",
                "--theme",
                "others",
                "--out",
                ".devsignal/empty"
            ]
        )
        .status
        .code(),
        Some(2)
    );
    assert!(build(dir, ".devsignal/empty").status.success());
}

#[cfg(unix)]
#[test]
fn staging_and_asset_symlinks_are_not_followed() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let outside = tempfile::tempdir().unwrap();
    symlink(outside.path(), dir.join(".devsignal")).unwrap();
    assert_eq!(build(dir, ".devsignal/demo").status.code(), Some(2));
    assert!(fs::read_dir(outside.path()).unwrap().next().is_none());
    let local = tempfile::tempdir().unwrap();
    let dir = local.path();
    assert!(build(dir, ".devsignal/demo").status.success());
    symlink(outside.path(), dir.join(".devsignal/alias")).unwrap();
    assert_eq!(build(dir, ".devsignal/alias").status.code(), Some(2));
    let staged = dir.join(".devsignal/demo/assets/devsignal/banner-dark.svg");
    let moved = outside.path().join("banner.svg");
    let bytes = fs::read(&staged).unwrap();
    fs::rename(&staged, &moved).unwrap();
    symlink(&moved, &staged).unwrap();
    assert_eq!(check(dir, ".devsignal/demo").status.code(), Some(6));
    assert_eq!(fs::read(moved).unwrap(), bytes);
}
