use devsignal_core::demo::{DemoCase, load_demo};
use devsignal_render::{render_demo, validate_svg};
use serde_json::Value;
use sha2::{Digest, Sha256};

#[test]
fn rich_output_is_stable_and_contains_both_variants() {
    let demo = load_demo(DemoCase::Rich).unwrap();
    let first = render_demo(&demo).unwrap();
    assert_eq!(first.files(), render_demo(&demo).unwrap().files());
    let files = first.files();
    for stem in [
        "banner",
        "project-radar",
        "organizations",
        "technology",
        "telemetry",
        "contributions",
    ] {
        for variant in ["light", "dark"] {
            let path = format!("assets/devsignal/{stem}-{variant}.svg");
            validate_svg(&files[&path]).unwrap();
            let html = std::str::from_utf8(&files["preview/index.html"]).unwrap();
            assert!(html.contains(&format!("../{path}")));
        }
    }
    let readme = std::str::from_utf8(&files["README.md"]).unwrap();
    for text in [
        "Synthetic demo",
        "8 of 12",
        "11 of 12",
        "not personal activity",
        "Signal Router",
    ] {
        assert!(readme.contains(text), "missing scope or text: {text}");
    }
    let snapshot: Value = serde_json::from_slice(&files["snapshot.json"]).unwrap();
    assert_eq!(snapshot["scope"]["demo"], true);
    assert_eq!(
        snapshot["metrics"]["profile_contributions"]["status"],
        "disabled"
    );
    assert!(
        !files
            .values()
            .any(|bytes| String::from_utf8_lossy(bytes).contains("mchosc"))
    );
}

#[test]
fn manifest_covers_every_file_but_itself() {
    let demo = load_demo(DemoCase::Rich).unwrap();
    let artifacts = render_demo(&demo).unwrap();
    let files = artifacts.files();
    let manifest_path = "assets/devsignal/manifest.json";
    let manifest: Value = serde_json::from_slice(&files[manifest_path]).unwrap();
    assert_eq!(manifest["demo"], true);
    let entries = manifest["files"].as_array().unwrap();
    assert_eq!(entries.len(), files.len() - 1);
    for (entry, (path, bytes)) in entries
        .iter()
        .zip(files.iter().filter(|(path, _)| *path != manifest_path))
    {
        assert_eq!(entry["path"], *path);
        assert_eq!(entry["size_bytes"], bytes.len());
        let digest = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(entry["sha256"], digest);
    }
}

#[test]
fn empty_and_adversarial_fixtures_have_text_without_injection() {
    let minimal = render_demo(&load_demo(DemoCase::Minimal).unwrap()).unwrap();
    let readme = std::str::from_utf8(&minimal.files()["README.md"]).unwrap();
    assert!(readme.contains("No selected repositories"));
    assert!(readme.contains("No language data"));
    assert!(
        !minimal
            .files()
            .contains_key("assets/devsignal/contributions-dark.svg")
    );

    let output = render_demo(&load_demo(DemoCase::Adversarial).unwrap()).unwrap();
    let readme = std::str::from_utf8(&output.files()["README.md"]).unwrap();
    let html = std::str::from_utf8(&output.files()["preview/index.html"]).unwrap();
    assert!(!readme.contains("[label](https://example.com)"));
    assert!(!readme.contains("@source"));
    assert!(!html.contains("<img src=\"https://example.com/pixel\""));
    assert!(html.contains("&lt;img"));
    assert!(html.contains("שלום"));
    assert!(!html.contains("<script"));
}
