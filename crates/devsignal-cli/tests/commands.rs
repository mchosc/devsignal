use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use devsignal_core::config::Config;

const START: &str = "schema_version = 1\n[profile]\nusername = 'example'\n";
const TEMPLATE: &str = "profile/README.template.md";
const INIT: &[&str] = &["init", "--username", "example"];
const SECRET: &str = "DS_SYNTHETIC_SECRET";

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_devsignal"));
    command.current_dir(dir).env_clear().args(args);
    command
}

fn cli(dir: &Path, args: &[&str]) -> Output {
    command(dir, args).output().unwrap()
}

#[cfg(unix)]
fn broken_pipe() -> std::process::Stdio {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    std::process::Stdio::from(writer)
}

#[cfg(unix)]
#[test]
fn broken_stderr_preserves_usage_and_config_exit_codes() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("devsignal.toml"), "invalid TOML").unwrap();
    let codes = ["unsupported", "validate"].map(|arg| {
        let output = command(dir.path(), &[arg])
            .stderr(broken_pipe())
            .output()
            .unwrap();
        assert!(output.stdout.is_empty());
        output.status.code()
    });
    assert_eq!(codes, [Some(2), Some(2)]);
}

#[cfg(unix)]
#[test]
fn broken_stdout_returns_output_error_for_schema_and_doctor() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&["config", "schema"][..], &["doctor"]] {
        let output = command(dir.path(), args)
            .stdout(broken_pipe())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stderr.starts_with(b"DS_OUTPUT:"));
    }
}

fn succeeds(output: Output) {
    assert!(
        output.status.success(),
        "expected success; got {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
}

fn rejected(output: Output, code: &str) {
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostic.starts_with(code), "{diagnostic}");
    assert!(!diagnostic.contains(SECRET));
}

#[test]
fn init_writes_safe_defaults_and_validate_does_not_modify_them() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    succeeds(cli(
        dir,
        &["init", "--username", "example", "--theme", "command-centre"],
    ));
    let config_path = dir.join("devsignal.toml");
    let template_path = dir.join(TEMPLATE);
    let config = fs::read_to_string(&config_path).unwrap();
    let parsed = Config::parse(&config).unwrap();
    assert_eq!(parsed.profile.username, "example");
    assert!(config.contains("selection = \"explicit\""));
    assert!(parsed.projects.include.is_empty());
    assert!(config.contains("mode = \"strict_public\""));
    assert!(!parsed.metrics.include_contribution_calendar);
    assert!(config.contains("name = \"command-centre\""));
    assert_eq!(parsed.output.profile_template, TEMPLATE);
    assert_eq!(parsed.output.managed_assets, "assets/devsignal");
    let template = fs::read_to_string(&template_path).unwrap();
    assert_eq!(template.matches("{{ profile_sections }}").count(), 1);
    assert!(!dir.join("README.md").exists());
    assert!(!dir.join("assets").exists());

    succeeds(cli(dir, &["validate", "--config", "devsignal.toml"]));
    assert_eq!(fs::read(&config_path).unwrap(), config.as_bytes());
    assert_eq!(fs::read(&template_path).unwrap(), template.as_bytes());

    rejected(cli(dir, INIT), "DS_PATH:");
    assert_eq!(fs::read(&config_path).unwrap(), config.as_bytes());
    assert_eq!(fs::read(&template_path).unwrap(), template.as_bytes());
}

#[test]
fn validate_accepts_the_checked_in_minimal_example() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    succeeds(cli(
        &root,
        &["validate", "--config", "examples/minimal/devsignal.toml"],
    ));
}

#[test]
fn config_schema_emits_only_json_without_a_config() {
    let dir = tempfile::tempdir().unwrap();
    let output = cli(dir.path(), &["config", "schema"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert!(output.stdout.ends_with(b"\n"));
    let schema: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(
        schema,
        serde_json::to_value(devsignal_core::schema::config_v1()).unwrap()
    );
}

#[test]
fn global_config_option_works_before_and_after_subcommands() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let project = dir.join("project");
    fs::create_dir(&project).unwrap();
    succeeds(cli(
        dir,
        &[
            "--config",
            "project/local.toml",
            "init",
            "--username",
            "example",
        ],
    ));
    assert!(project.join(TEMPLATE).is_file());
    assert!(!dir.join("devsignal.toml").exists());
    succeeds(cli(dir, &["validate", "--config", "project/local.toml"]));
    let absolute = project.join("local.toml");
    succeeds(cli(
        dir,
        &["--config", absolute.to_str().unwrap(), "validate"],
    ));
}

#[test]
fn invalid_config_diagnostics_never_echo_input() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("devsignal.toml"),
        format!("token = '{SECRET}'\n"),
    )
    .unwrap();
    rejected(cli(dir.path(), &["validate"]), "DS_CONFIG:");
}

#[test]
fn validate_enforces_the_byte_cap_and_utf8() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let path = dir.join("devsignal.toml");
    let mut input = format!("{START}[output]\nreadme = false\n").into_bytes();
    input.resize(128 * 1024, b' ');
    fs::write(&path, &input).unwrap();
    succeeds(cli(dir, &["validate"]));
    input.push(b' ');
    fs::write(&path, &input).unwrap();
    rejected(cli(dir, &["validate"]), "DS_CONFIG:");
    fs::write(&path, [0xff]).unwrap();
    rejected(cli(dir, &["validate"]), "DS_CONFIG:");
}

#[test]
fn init_never_writes_if_either_destination_already_exists() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    fs::create_dir(dir.join("profile")).unwrap();
    fs::write(dir.join(TEMPLATE), b"existing template\n").unwrap();
    rejected(cli(dir, INIT), "DS_PATH:");
    assert!(!dir.join("devsignal.toml").exists());
    assert_eq!(
        fs::read(dir.join(TEMPLATE)).unwrap(),
        b"existing template\n"
    );

    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    fs::write(dir.join("devsignal.toml"), b"existing config\n").unwrap();
    rejected(cli(dir, INIT), "DS_PATH:");
    assert!(!dir.join("profile").exists());
    assert_eq!(
        fs::read(dir.join("devsignal.toml")).unwrap(),
        b"existing config\n"
    );
}

#[test]
fn init_rejects_invalid_inputs_before_writes() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    for args in [
        [
            "init",
            "--username",
            "DS_SYNTHETIC_SECRET",
            "--theme",
            "command-centre",
        ],
        [
            "init",
            "--username",
            "example",
            "--theme",
            "DS_SYNTHETIC_SECRET",
        ],
    ] {
        rejected(cli(dir, &args), "DS_CONFIG:");
    }
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn init_rejects_unsafe_config_paths_and_reserved_output_overlaps() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    for path in [
        "./devsignal.toml",
        "../DS_SYNTHETIC_SECRET.toml",
        ".GIT/devsignal.toml",
        ".Devsignal/devsignal.toml",
        "missing/devsignal.toml",
        "ReAdMe.Md",
        "ASSETS",
    ] {
        rejected(
            cli(dir, &["--config", path, "init", "--username", "example"]),
            "DS_PATH:",
        );
        assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    }
    fs::create_dir(dir.join("profile")).unwrap();
    rejected(
        cli(
            dir,
            &["--config", "profile", "init", "--username", "example"],
        ),
        "DS_PATH:",
    );
    assert_eq!(fs::read_dir(dir.join("profile")).unwrap().count(), 0);
    let absolute = dir.join("absolute.toml");
    rejected(
        cli(
            dir,
            &[
                "--config",
                absolute.to_str().unwrap(),
                "init",
                "--username",
                "example",
            ],
        ),
        "DS_PATH:",
    );
    assert!(!absolute.exists());
}

#[test]
fn init_rejects_default_ignorable_config_name_without_writes() {
    let dir = tempfile::tempdir().unwrap();
    rejected(
        cli(
            dir.path(),
            &[
                "--config",
                "assets\u{fe0f}",
                "init",
                "--username",
                "example",
            ],
        ),
        "DS_PATH:",
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
fn validate_rejects_unsafe_configured_paths_and_config_overlaps() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    for (setting, code) in [
        ("profile_template = '../DS_SYNTHETIC_SECRET'", "DS_CONFIG:"),
        ("managed_assets = '.Git/devsignal'", "DS_CONFIG:"),
        ("profile_template = 'rEADME.md/foo'", "DS_CONFIG:"),
        ("managed_assets = 'profile'", "DS_CONFIG:"),
        ("profile_template = 'DEVSIGNAL.TOML'", "DS_PATH:"),
        ("managed_assets = 'DEVSIGNAL.TOML/sub'", "DS_PATH:"),
    ] {
        fs::write(
            dir.join("devsignal.toml"),
            format!("{START}[output]\nreadme = false\n{setting}\n"),
        )
        .unwrap();
        rejected(cli(dir, &["validate"]), code);
    }
    fs::write(dir.join("README.md"), START).unwrap();
    rejected(cli(dir, &["validate", "--config", "README.md"]), "DS_PATH:");
}

#[test]
fn validate_requires_correct_path_types_but_does_not_read_template_body() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let config_path = dir.join("devsignal.toml");
    let template_path = dir.join(TEMPLATE);
    fs::write(&config_path, START).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    fs::create_dir_all(&template_path).unwrap();
    fs::write(&config_path, format!("{START}[output]\nreadme = false\n")).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    fs::remove_dir(&template_path).unwrap();
    fs::write(&template_path, [0xff]).unwrap();
    fs::write(&config_path, START).unwrap();
    succeeds(cli(dir, &["validate"]));
    fs::create_dir(dir.join("assets")).unwrap();
    fs::write(dir.join("assets/devsignal"), b"not a directory").unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    assert_eq!(fs::read(&template_path).unwrap(), [0xff]);
}

#[cfg(unix)]
#[test]
fn init_rejects_symlinked_config_and_template_parents() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let dir = dir.path();
    symlink(outside.path(), dir.join("profile")).unwrap();
    rejected(cli(dir, INIT), "DS_PATH:");
    rejected(
        cli(
            dir,
            &[
                "init",
                "--username",
                "example",
                "--config",
                "profile/DS_SYNTHETIC_SECRET.toml",
            ],
        ),
        "DS_PATH:",
    );
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    assert!(!dir.join("devsignal.toml").exists());
}

#[cfg(unix)]
#[test]
fn validate_rejects_linked_files_and_managed_paths_but_accepts_a_selected_parent_alias() {
    use std::os::unix::fs::symlink;

    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let config = dir.join("devsignal.toml");
    let outside_config = outside.path().join("real.toml");
    let text = format!("{START}[output]\nreadme = false\n");
    fs::write(&outside_config, &text).unwrap();
    symlink(outside.path(), dir.join("alias")).unwrap();
    let alias = dir.join("alias/real.toml");
    succeeds(cli(dir, &["validate", "--config", alias.to_str().unwrap()]));

    symlink(&outside_config, &config).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    fs::remove_file(&config).unwrap();
    fs::write(&config, text).unwrap();
    fs::create_dir(dir.join("profile")).unwrap();
    symlink(&outside_config, dir.join(TEMPLATE)).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    fs::remove_file(dir.join(TEMPLATE)).unwrap();
    fs::remove_dir(dir.join("profile")).unwrap();
    symlink(outside.path(), dir.join("profile")).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    fs::remove_file(dir.join("profile")).unwrap();

    symlink(outside.path(), dir.join("assets")).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
    rejected(
        cli(
            dir,
            &["init", "--username", "example", "--config", "new.toml"],
        ),
        "DS_PATH:",
    );
    assert!(!dir.join("new.toml").exists());
    fs::remove_file(dir.join("assets")).unwrap();
    fs::create_dir(dir.join("assets")).unwrap();
    symlink(outside.path().join("absent"), dir.join("assets/devsignal")).unwrap();
    rejected(cli(dir, &["validate"]), "DS_PATH:");
}
