use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

pub const AUTHOR: &str = "activity-author-sentinel@example.invalid";
pub const SECONDARY: &str = "activity-secondary-sentinel@example.invalid";
pub const OTHER: &str = "unrelated@example.invalid";

pub fn git(dir: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .current_dir(dir)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_DATE", "2025-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2025-01-01T00:00:00Z")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

pub fn repo(root: &Path, name: &str) -> PathBuf {
    let path = root.join(name);
    fs::create_dir(&path).unwrap();
    git(
        &path,
        &["init", "--quiet", "--template=", "--initial-branch=main"],
    );
    path
}

pub fn write(repo: &Path, name: &str, bytes: &[u8]) {
    let path = repo.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

pub fn commit(repo: &Path, email: &str) {
    git(repo, &["add", "--all"]);
    git(
        repo,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            &format!("user.email={email}"),
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "synthetic fixture",
        ],
    );
}

pub fn selection(root: &Path, repos: &[&Path], extra: &str) -> PathBuf {
    let mut body =
        format!("schema_version = 1\nauthors = [\"{AUTHOR}\", \"{SECONDARY}\"]\n{extra}\n");
    for repo in repos {
        body.push_str(&format!(
            "[[repositories]]\npath = {}\ndefault_ref = \"refs/heads/main\"\n",
            serde_json::to_string(repo.to_str().unwrap()).unwrap()
        ));
    }
    let path = root.join("activity-selection.toml");
    fs::write(&path, body).unwrap();
    path
}

pub fn preview(root: &Path, selection: &Path) -> Output {
    preview_with(root, selection, &[])
}

pub fn preview_with(root: &Path, selection: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .current_dir(root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .args(["activity", "preview", "--selection"])
        .arg(selection)
        .args(options)
        .output()
        .unwrap()
}

pub fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.contains("All time (local preview)"));
    assert!(!report.contains("sentinel"));
    report
}
