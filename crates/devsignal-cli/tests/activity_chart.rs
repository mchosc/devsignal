#![cfg(unix)]

#[allow(dead_code)]
#[path = "activity/support.rs"]
mod support;

use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    process::{Command, Output},
};
use support::*;

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn chart(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .current_dir(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args(["activity", "chart"])
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn previews_exact_coverage_and_exports_only_the_reviewed_summary() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let repo = repo(root, "private-repo-sentinel");
    write(&repo, "private-sentinel.py", b"one\ntwo\n");
    write(&repo, "code.rs", b"one\n");
    write(&repo, "private-sentinel.json", &b"config\n".repeat(17));
    commit(&repo, AUTHOR);
    let selected = selection(root, &[&repo], "");
    let terminal = success(preview_with(root, &selected, &["--chart-preview"]));
    assert!(terminal.contains("Unclassified  85%\nPython  10%\nRust  5%\n"));
    let digest = terminal
        .lines()
        .find_map(|line| line.strip_prefix("Approval SHA-256: "))
        .unwrap();
    assert_eq!(digest.len(), 64);
    assert!(digest.bytes().all(|b| b.is_ascii_hexdigit()));
    let entries = fs::read_dir(root.join(".devsignal"))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(entries.len(), 1);
    let private = entries[0].path();
    assert_eq!(
        fs::metadata(&private).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let draft = private.join("summary.draft.json");
    let svg = fs::read(private.join("chart.svg")).unwrap();
    let original = fs::read(&draft).unwrap();
    let body: serde_json::Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(
        body,
        serde_json::json!({"schema_version":1,"recognized_percent":15,"languages":[{"language":"Python","percent":67},{"language":"Rust","percent":33}]})
    );
    let text = std::str::from_utf8(&svg).unwrap();
    assert!(text.contains("Recognized languages accounted for about 15% of measured changes."));
    assert!(text.contains("within recognized languages") && !text.contains("sentinel"));
    assert!(!String::from_utf8_lossy(&original).contains("sentinel"));
    let draft_path = draft.to_str().unwrap();
    let export = |approve: &str| {
        chart(
            root,
            &[
                "export",
                "--draft",
                draft_path,
                "--approve",
                approve,
                "--out",
                "activity-summary.json",
            ],
        )
    };
    assert!(!export(&"0".repeat(64)).status.success());
    let out = root.join("activity-summary.json");
    assert!(!out.exists());
    fs::write(
        &draft,
        String::from_utf8(original.clone())
            .unwrap()
            .replace("15", "14"),
    )
    .unwrap();
    assert!(!export(digest).status.success());
    assert!(!out.exists());
    let mut whitespace_edit = original.clone();
    whitespace_edit.push(b'\n');
    fs::write(&draft, &whitespace_edit).unwrap();
    assert!(!export(&sha256(&whitespace_edit)).status.success());
    assert!(!out.exists());
    fs::write(&draft, &original).unwrap();
    assert_eq!(sha256(&original), digest);
    let approved = export(digest);
    assert!(
        approved.status.success(),
        "{}",
        String::from_utf8_lossy(&approved.stderr)
    );
    assert_eq!(fs::read(&out).unwrap(), original);
    let unrelated = root.join("other-summary.json");
    fs::write(&unrelated, b"existing output").unwrap();
    let failed = chart(
        root,
        &[
            "export",
            "--draft",
            draft_path,
            "--approve",
            digest,
            "--out",
            "other-summary.json",
        ],
    );
    assert!(!failed.status.success());
    assert_eq!(fs::read(&unrelated).unwrap(), b"existing output");
    let link = root.join("linked-output.json");
    symlink(&unrelated, &link).unwrap();
    assert!(
        !chart(
            root,
            &[
                "export",
                "--draft",
                draft_path,
                "--approve",
                digest,
                "--out",
                "linked-output.json"
            ]
        )
        .status
        .success()
    );
    assert_eq!(fs::read(&unrelated).unwrap(), b"existing output");
    assert!(link.is_symlink());
    let shared = root.join("shared");
    fs::create_dir(&shared).unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o777)).unwrap();
    fs::create_dir(shared.join("nested")).unwrap();
    for out in ["shared/other.json", "shared/nested/other.json"] {
        let failed = chart(
            root,
            &[
                "export",
                "--draft",
                draft_path,
                "--approve",
                digest,
                "--out",
                out,
            ],
        );
        assert!(!failed.status.success());
        assert!(!root.join(out).exists());
    }
    let render = chart(root, &["render", "--summary", "activity-summary.json"]);
    assert!(
        render.status.success(),
        "{}",
        String::from_utf8_lossy(&render.stderr)
    );
    assert_eq!(render.stdout, svg);
    let alias = root.join("summary-link.json");
    symlink(&out, &alias).unwrap();
    assert!(
        !chart(root, &["render", "--summary", "summary-link.json"])
            .status
            .success()
    );
}

#[test]
fn only_unclassified_work_does_not_create_a_chart_or_draft() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let repo = repo(root, "fixture");
    write(&repo, "README.md", b"text\n");
    commit(&repo, AUTHOR);
    let selected = selection(root, &[&repo], "");
    let report = success(preview_with(root, &selected, &["--chart-preview"]));
    assert!(report.contains("No chart created: no eligible recognized-language lines changed."));
    assert!(!root.join(".devsignal").exists());
}

#[test]
fn preview_refuses_a_linked_staging_directory() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let repo = repo(root, "fixture");
    write(&repo, "code.rs", b"one\n");
    commit(&repo, AUTHOR);
    let selected = selection(root, &[&repo], "");
    let destination = root.join("unrelated");
    fs::create_dir(&destination).unwrap();
    symlink(&destination, root.join(".devsignal")).unwrap();
    let result = preview_with(root, &selected, &["--chart-preview"]);
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert_eq!(fs::read_dir(destination).unwrap().count(), 0);
}

#[test]
fn zero_rounded_coverage_is_visible_and_accessible_as_less_than_one_percent() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    write(root, "summary.json", br#"{"schema_version":1,"recognized_percent":0,"languages":[{"language":"Rust","percent":100}]}"#);
    let render = chart(root, &["render", "--summary", "summary.json"]);
    assert!(render.status.success());
    let svg = String::from_utf8(render.stdout).unwrap();
    assert_eq!(svg.matches("less than 1% of measured changes").count(), 2);
}

#[test]
fn offline_renderer_rejects_non_summary_fields_and_invalid_rows() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    for input in [
        r#"{"schema_version":1,"recognized_percent":15,"languages":[{"language":"Rust","percent":100}],"source":"private-sentinel"}"#,
        r#"{"schema_version":1,"recognized_percent":15,"languages":[{"language":"Unclassified","percent":100}]}"#,
        r#"{"schema_version":1,"recognized_percent":101,"languages":[{"language":"Rust","percent":100}]}"#,
        r#"{"schema_version":1,"recognized_percent":15,"languages":[{"language":"Rust","percent":99}]}"#,
        r#"{"schema_version":1,"recognized_percent":15,"languages":[{"language":"Rust","percent":50},{"language":"Rust","percent":50}]}"#,
        r#"{"schema_version":1,"schema_version":1,"recognized_percent":15,"languages":[{"language":"Rust","percent":100}]}"#,
        r#"[1,15,[{"language":"Rust","percent":100}]]"#,
        r#"{"schema_version":1,"recognized_percent":15,"languages":[["Rust",100]]}"#,
    ] {
        write(root, "summary.json", input.as_bytes());
        let result = chart(root, &["render", "--summary", "summary.json"]);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(stderr.contains("invalid activity summary") && !stderr.contains("sentinel"));
    }
}
