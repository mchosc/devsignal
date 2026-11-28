use std::process::Command;

#[test]
fn identifies_the_bootstrap_without_credentials() {
    let output = Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .env_clear()
        .output()
        .expect("run devsignal");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"DevSignal engine bootstrap\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn rejects_unimplemented_commands_without_echoing_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_devsignal"))
        .env_clear()
        .args(["fetch", "synthetic-sensitive-argument"])
        .output()
        .expect("run devsignal");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(
        output.stderr,
        b"DevSignal commands are not available yet.\n"
    );
}
