#![cfg(unix)]

#[path = "activity/support.rs"]
mod support;

use std::{fs, os::unix::fs::symlink, path::Path};
use support::*;

#[test]
fn counts_authored_default_branch_history_once_across_clones() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let first = repo(root, "first-repo-sentinel");
    write(&first, "secret-sentinel.rs", b"one\ntwo\nthree\n");
    commit(&first, AUTHOR);
    write(&first, "secret-sentinel.rs", b"one\nreplace\nthree\n");
    commit(&first, SECONDARY);
    write(&first, "more.py", b"a\nb\nc\nd\ne\n");
    commit(&first, AUTHOR);
    write(&first, "not-mine.go", b"not mine\n");
    commit(&first, OTHER);
    git(&first, &["checkout", "-qb", "unmerged"]);
    write(&first, "unmerged.java", b"not on the selected branch\n");
    commit(&first, AUTHOR);
    let second = root.join("second-repo-sentinel");
    git(
        root,
        &[
            "clone",
            "--quiet",
            "--branch",
            "main",
            first.to_str().unwrap(),
            second.to_str().unwrap(),
        ],
    );
    let before = git(&first, &["show-ref"]);
    let selected = selection(root, &[&first, &second], "");
    let original = fs::read(&selected).unwrap();
    let report = success(preview(root, &selected));
    assert!(report.contains("Python  50%\nRust  50%\n"), "{report}");
    assert_eq!(fs::read(&selected).unwrap(), original);
    assert_eq!(git(&first, &["show-ref"]), before);
    assert_eq!(fs::read_dir(root).unwrap().count(), 3);
    let reversed = selection(root, &[&second, &first], "");
    assert_eq!(success(preview(root, &reversed)), report);
    write(&second, "later.py", b"a\nb\nc\nd\ne\n");
    commit(&second, SECONDARY);
    let report = success(preview(root, &reversed));
    assert!(report.contains("Python  67%\nRust  33%\n"), "{report}");
}

#[test]
fn measures_old_and_new_languages_and_ignores_unscoped_file_kinds() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let local = repo(root, "fixture");
    write(&local, "old.rs", b"a\nb\nc\nd\ne\n");
    commit(&local, OTHER);
    git(&local, &["mv", "old.rs", "new.py"]);
    write(&local, "new.py", b"a\nb\nc\nd\nz\n");
    write(&local, "weird\tname.txt", b"one\ntwo\n");
    for name in ["vendor/dep.go", "gen/out.js", "Generated/data.ts"] {
        write(&local, name, b"ignored\nignored\nignored\n");
    }
    write(&local, "binary.rs", b"\0\x01ignore me");
    symlink("target", local.join("symlink.rs")).unwrap();
    commit(&local, AUTHOR);
    git(&local, &["mv", "new.py", "pure.rs"]);
    commit(&local, AUTHOR);
    git(&local, &["rm", "--quiet", "pure.rs"]);
    commit(&local, AUTHOR);
    let selected = selection(root, &[&local], "exclude_paths = ['gen']");
    let report = success(preview(root, &selected));
    assert!(
        report.contains("Rust  67%\nUnclassified  22%\nPython  11%\n"),
        "{report}"
    );
}

#[test]
fn explains_only_unclassified_lines_without_changing_the_main_result() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let local = repo(root, "private-repo-sentinel");
    for (file, contents) in [
        ("code.rs", &b"one\ntwo\nthree\nfour\n"[..]),
        ("guide-sentinel.MD", &b"one\ntwo\n"[..]),
        ("data-sentinel.json", &b"one\ntwo\n"[..]),
        ("dir.ext/.sentinel", &b"one\n"[..]),
        ("code.sentinel-extension", &b"one\n"[..]),
        ("vendor/skip.yaml", &b"ignored\n"[..]),
        ("binary-sentinel.json", &b"\0not text"[..]),
    ] {
        write(&local, file, contents);
    }
    commit(&local, AUTHOR);
    git(&local, &["rm", "--quiet", "guide-sentinel.MD"]);
    commit(&local, AUTHOR);
    let selected = selection(root, &[&local], "");
    let normal = success(preview(root, &selected));
    let local_only = success(preview_with(root, &selected, &["--explain-unclassified"]));
    let marker = "\nUnclassified breakdown (share of unclassified lines only; local diagnostic)\n";
    let (main, detail) = local_only.split_once(marker).unwrap();
    assert!(normal.starts_with(main));
    assert!(main.contains("Unclassified  67%\nRust  33%\n"));
    assert!(detail.starts_with("Documentation / text  50%\nConfig / data  25%\nNo extension  13%\nOther extensions  12%\n"), "{detail}");
    assert!(!normal.contains("Unclassified breakdown"));
}

#[test]
fn includes_commits_from_merged_parents_but_not_the_merge_diff() {
    let dir = tempfile::tempdir().unwrap();
    let repo = repo(dir.path(), "fixture");
    write(&repo, "base.rs", b"base\n");
    commit(&repo, OTHER);
    git(&repo, &["checkout", "-qb", "side"]);
    write(&repo, "side.rs", b"side\n");
    commit(&repo, AUTHOR);
    git(&repo, &["checkout", "-q", "main"]);
    git(
        &repo,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            &format!("user.email={AUTHOR}"),
            "merge",
            "-q",
            "--no-ff",
            "--no-commit",
            "side",
        ],
    );
    write(&repo, "merge-only.py", b"not counted\n");
    commit(&repo, AUTHOR);
    let selection = selection(dir.path(), &[&repo], "");
    let report = success(preview(dir.path(), &selection));
    assert!(report.contains("Rust  100%\n"));
    assert!(!report.contains("Python"));
}

#[test]
fn shallow_and_invalid_selections_fail_without_partial_output() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let full = repo(root, "source-sentinel");
    write(&full, "code.rs", b"one\n");
    commit(&full, AUTHOR);
    write(&full, "code.rs", b"one\ntwo\n");
    commit(&full, AUTHOR);
    let shallow = root.join("shallow");
    git(
        root,
        &[
            "clone",
            "--quiet",
            "--depth=1",
            &format!("file://{}", full.display()),
            shallow.to_str().unwrap(),
        ],
    );
    let selected = selection(root, &[&full, &shallow], "");
    let result = preview(root, &selected);
    assert_eq!(result.status.code(), Some(5));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("shallow"));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("sentinel"));
    for bad in [
        "token = 'selection-sentinel'",
        "exclude_paths = ['../selection-sentinel']",
    ] {
        let selected = selection(root, &[&full], bad);
        let result = preview(root, &selected);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&result.stderr).contains("sentinel"));
    }
    let selected = selection(root, &[&full], "");
    let alias = root.join("selection-link.toml");
    symlink(selected, &alias).unwrap();
    assert_eq!(preview(root, &alias).status.code(), Some(2));
}

#[test]
fn ignores_git_diff_helpers_and_worktree_attributes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let local = repo(root, "fixture");
    write(&local, "code.rs", b"original\n");
    commit(&local, OTHER);
    write(&local, "code.rs", b"updated\n");
    commit(&local, AUTHOR);
    write(&local, ".gitattributes", b"*.rs diff=sentinel -text\n");
    let marker = root.join("helper-ran");
    let helper = format!("touch '{}'", marker.display());
    git(&local, &["config", "diff.external", &helper]);
    git(&local, &["config", "diff.sentinel.textconv", &helper]);
    let selected = selection(root, &[&local], "");
    assert!(success(preview(root, &selected)).contains("Rust  100%\n"));
    assert!(!marker.exists());
}

#[test]
fn missing_blobs_fail_even_when_attributed_commits_do_not_use_them() {
    let dir = tempfile::tempdir().unwrap();
    let local = repo(dir.path(), "source-sentinel");
    write(&local, "code.rs", b"one\n");
    commit(&local, AUTHOR);
    git(
        &local,
        &[
            "update-index",
            "--add",
            "--info-only",
            "--cacheinfo",
            "100644,aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa,missing.py",
        ],
    );
    let tree = String::from_utf8(git(&local, &["write-tree", "--missing-ok"])).unwrap();
    let parent = String::from_utf8(git(&local, &["rev-parse", "HEAD"])).unwrap();
    let tip = String::from_utf8(git(
        &local,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            &format!("user.email={OTHER}"),
            "commit-tree",
            tree.trim(),
            "-p",
            parent.trim(),
            "-m",
            "incomplete synthetic tree",
        ],
    ))
    .unwrap();
    git(&local, &["update-ref", "refs/heads/main", tip.trim()]);
    let selected = selection(dir.path(), &[&local], "");
    let result = preview(dir.path(), &selected);
    assert_eq!(result.status.code(), Some(5));
    assert!(result.stdout.is_empty());
    let diagnostic = String::from_utf8_lossy(&result.stderr);
    assert!(!diagnostic.contains("sentinel") && !diagnostic.contains("missing.py"));
}

#[test]
fn git_type_changes_only_count_the_regular_file_side() {
    let dir = tempfile::tempdir().unwrap();
    let local = repo(dir.path(), "fixture");
    let initial = local.join("regular.rs");
    write(&local, "regular.rs", b"one\ntwo\nthree\n");
    commit(&local, OTHER);
    assert_eq!(
        initial.parent().unwrap().canonicalize().unwrap(),
        local.canonicalize().unwrap()
    );
    fs::remove_file(&initial).unwrap();
    symlink(Path::new("synthetic-target"), initial).unwrap();
    write(&local, "ours.py", b"one\n");
    commit(&local, AUTHOR);
    let selected = selection(dir.path(), &[&local], "");
    let report = success(preview(dir.path(), &selected));
    assert!(report.contains("Rust  75%\nPython  25%\n"), "{report}");
}

#[test]
fn supports_sha256_and_explicit_remote_tracking_refs() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("sha256");
    fs::create_dir(&local).unwrap();
    git(
        &local,
        &[
            "init",
            "--quiet",
            "--template=",
            "--initial-branch=main",
            "--object-format=sha256",
        ],
    );
    write(&local, "code.ts", b"one\ntwo\n");
    commit(&local, AUTHOR);
    git(&local, &["update-ref", "refs/remotes/origin/trunk", "HEAD"]);
    let selected = selection(dir.path(), &[&local], "");
    let original = fs::read_to_string(&selected).unwrap();
    fs::write(
        &selected,
        original.replace("refs/heads/main", "refs/remotes/origin/trunk"),
    )
    .unwrap();
    assert!(success(preview(dir.path(), &selected)).contains("TypeScript  100%\n"));
    fs::write(
        &selected,
        original.replace("refs/heads/main", "refs/heads/main~1"),
    )
    .unwrap();
    let invalid = preview(dir.path(), &selected);
    assert_eq!(invalid.status.code(), Some(2));
    assert!(invalid.stdout.is_empty());
}

#[test]
fn strict_demo_does_not_consume_the_activity_selection() {
    let dir = tempfile::tempdir().unwrap();
    let selected = selection(
        dir.path(),
        &[Path::new("/nonexistent-activity-sentinel")],
        "unknown = true",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .current_dir(dir.path())
        .env_clear()
        .arg("--config")
        .arg(selected)
        .args(["build", "--demo", "--out", ".devsignal/demo"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let report = fs::read_to_string(dir.path().join(".devsignal/demo/README.md")).unwrap();
    assert!(!report.contains("sentinel"));
    assert!(!report.contains("My coding activity by language"));
}

#[test]
fn no_authored_changes_does_not_invent_zero_percentages() {
    let dir = tempfile::tempdir().unwrap();
    let local = repo(dir.path(), "fixture");
    write(&local, "elsewhere.rs", b"another author\n");
    commit(&local, OTHER);
    let selected = selection(dir.path(), &[&local], "");
    let report = success(preview(dir.path(), &selected));
    assert!(report.contains("No eligible authored lines changed."));
    assert!(!report.contains('%'));
}
