use std::process::{Command, Output};

fn cli(args: &[&str]) -> Output {
    let dir = tempfile::tempdir().unwrap();
    Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .current_dir(dir.path())
        .env_clear()
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn version_and_help_do_not_need_config() {
    let expected = concat!("devsignal ", env!("CARGO_PKG_VERSION"), "\n");
    for command in ["--version", "version"] {
        let output = cli(&[command]);
        assert!(output.status.success());
        assert_eq!(output.stdout, expected.as_bytes());
        assert!(output.stderr.is_empty());
    }
    let help = cli(&["--help"]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: devsignal"));
    assert!(help.stderr.is_empty());
}

#[cfg(unix)]
#[test]
fn help_does_not_echo_the_invocation_name() {
    use std::os::unix::process::CommandExt;

    let dir = tempfile::tempdir().unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .arg0("DS_SYNTHETIC_SECRET")
        .current_dir(dir.path())
        .env_clear()
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains("DS_SYNTHETIC_SECRET"));
    assert!(stdout.contains("Usage: devsignal"));
}

#[test]
fn doctor_reports_local_capabilities_without_config() {
    let output = cli(&["doctor"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains(concat!("devsignal ", env!("CARGO_PKG_VERSION"))));
    assert!(stdout.contains("local-only"));
    assert!(stdout.contains("build --demo, check, preview"));
    assert!(output.stderr.is_empty());
}

#[test]
fn usage_errors_never_echo_untrusted_arguments() {
    for args in [
        &[][..],
        &["fetch", "DS_SYNTHETIC_SECRET"],
        &["render", "DS_SYNTHETIC_SECRET"],
        &["DS_SYNTHETIC_SECRET"],
        &["validate", "--DS_SYNTHETIC_SECRET"],
    ] {
        let output = cli(args);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert_eq!(
            output.stderr,
            b"DS_USAGE: invalid or unsupported command or option; see --help\n"
        );
    }
}
