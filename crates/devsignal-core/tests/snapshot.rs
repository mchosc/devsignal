use devsignal_core::snapshot::Snapshot;
use serde_json::{Value, json};

const FIXTURE: &str = r#"{"schema_version":1,"provider":"fixture","as_of":"2026-11-01T00:00:00Z","subject":{"username":"example","display_name":"Example Developer"},"scope":{"privacy_mode":"strict_public","selection":"explicit","demo":true},"projects":[],"organizations":[],"metrics":{"selected_repositories":{"status":"available","value":0,"source":"selected_projects","unit":"repositories"}},"quality":{"complete":true,"warnings":[]}}"#;
const SENTINEL: &str = "do-not-echo-this-secret";

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn with_project() -> Value {
    let mut fixture = fixture();
    fixture["projects"] = json!([{
        "id": "fixture:demo_repo-1.0",
        "full_name": "example/demo-repo",
        "canonical_url": "https://github.com/example/demo-repo",
        "visibility": "public_fixture",
        "archived": false,
        "is_fork": false,
        "lifecycle": "active"
    }]);
    fixture["metrics"]["selected_repositories"]["value"] = json!(1);
    fixture
}

fn reject(value: &Value) {
    reject_raw(&value.to_string());
    assert!(serde_json::from_value::<Snapshot>(value.clone()).is_err());
}

fn reject_raw(text: &str) {
    let error = Snapshot::parse_json(text).expect_err("parser accepted invalid snapshot");
    assert!(!format!("{error} {error:?}").contains(SENTINEL));
    let error =
        serde_json::from_str::<Snapshot>(text).expect_err("serde accepted invalid snapshot");
    assert!(!format!("{error} {error:?}").contains(SENTINEL));
}

#[test]
fn snapshot_round_trips_a_real_zero() {
    let snapshot = Snapshot::parse_json(FIXTURE).unwrap();
    assert_eq!(serde_json::to_value(snapshot).unwrap(), fixture());
    let snapshot = serde_json::from_value::<Snapshot>(fixture()).unwrap();
    assert_eq!(serde_json::to_value(snapshot).unwrap(), fixture());
}

#[test]
fn root_requires_named_fields_not_a_positional_array() {
    let value = fixture();
    let order = [
        "schema_version",
        "provider",
        "as_of",
        "subject",
        "scope",
        "projects",
        "organizations",
        "metrics",
        "quality",
    ];
    reject(&json!(order.map(|key| &value[key])));
}

#[test]
fn nested_records_require_named_fields() {
    for (path, array) in [
        ("/subject", json!(["example", "Example Developer"])),
        ("/scope", json!(["strict_public", "explicit", true])),
        (
            "/projects/0",
            json!([
                "fixture:demo_repo-1.0",
                "example/demo-repo",
                "https://github.com/example/demo-repo",
                "public_fixture",
                null,
                null,
                null,
                null,
                null,
                null,
                false,
                false,
                "active",
                null
            ]),
        ),
        (
            "/organizations",
            json!([[
                "fixture:org-1",
                "example-org",
                "https://github.com/example-org"
            ]]),
        ),
        (
            "/metrics",
            json!([{"status":"disabled"}, {"status":"disabled"}]),
        ),
        (
            "/metrics/selected_repositories",
            json!(["available", 0, "selected_projects", "repositories"]),
        ),
        ("/quality", json!([true, []])),
    ] {
        let mut value = with_project();
        *value.pointer_mut(path).unwrap() = array;
        reject(&value);
    }
}

#[test]
fn rejects_object_encoded_string_enums() {
    let counter = "/metrics/selected_repositories";
    let mut available = with_project();
    available["projects"][0]["role"] = json!("maintainer");
    available["quality"]["warnings"] = json!(["missing_data"]);
    let mut partial = available.clone();
    partial["metrics"]["selected_repositories"]["status"] = json!("partial");
    partial["metrics"]["selected_repositories"]["reason"] = json!("missing_data");
    let mut unavailable = available.clone();
    unavailable["metrics"]["selected_repositories"] =
        json!({"status":"unavailable", "reason":"not_collected"});

    for valid in [&available, &partial, &unavailable] {
        let snapshot = Snapshot::parse_json(&valid.to_string()).unwrap();
        assert_eq!(serde_json::to_value(snapshot).unwrap(), *valid);
    }

    let mut accepted = Vec::new();
    for (base, fields) in [
        (
            &available,
            vec![
                "/provider".into(),
                "/scope/privacy_mode".into(),
                "/scope/selection".into(),
                "/projects/0/visibility".into(),
                "/projects/0/lifecycle".into(),
                "/projects/0/role".into(),
                "/quality/warnings/0".into(),
                format!("{counter}/source"),
                format!("{counter}/unit"),
            ],
        ),
        (
            &partial,
            vec![
                format!("{counter}/source"),
                format!("{counter}/unit"),
                format!("{counter}/reason"),
            ],
        ),
        (&unavailable, vec![format!("{counter}/reason")]),
    ] {
        for path in fields {
            let mut value = base.clone();
            let field = value.pointer_mut(&path).unwrap();
            *field = json!({(field.as_str().unwrap()): null});
            let text = value.to_string();
            if Snapshot::parse_json(&text).is_ok()
                || serde_json::from_str::<Snapshot>(&text).is_ok()
                || serde_json::from_value::<Snapshot>(value).is_ok()
            {
                accepted.push(path);
            }
        }
    }
    assert!(
        accepted.is_empty(),
        "accepted object-encoded enums: {accepted:?}"
    );
}

#[test]
fn rejects_unsupported_versions_and_non_fixture_provenance() {
    for (path, data) in [
        ("/schema_version", json!(2)),
        ("/provider", json!("github")),
        ("/scope/demo", json!(false)),
        ("/scope/privacy_mode", json!("public_profile_aggregate")),
        ("/subject/username", json!("bad--name")),
    ] {
        let mut value = fixture();
        *value.pointer_mut(path).unwrap() = data;
        reject(&value);
    }
    let mut value = fixture();
    value["scope"].as_object_mut().unwrap().remove("demo");
    reject(&value);
}

#[test]
fn rejects_invalid_or_noncanonical_timestamps() {
    for timestamp in [
        "not-a-date",
        "2026-02-30T00:00:00Z",
        "2026-11-01T00:00:00+00:00",
        "2026-10-31T20:00:00-04:00",
        "2026-11-01t00:00:00z",
        "2026-11-01T00:00:00.120Z",
    ] {
        let mut value = fixture();
        value["as_of"] = json!(timestamp);
        reject(&value);
    }
    let mut value = with_project();
    value["projects"][0]["pushed_at"] = json!("2026-11-01T00:00:00+00:00");
    reject(&value);
    value["projects"][0]["pushed_at"] = json!("2026-11-01T00:00:00.12Z");
    let parsed = Snapshot::parse_json(&value.to_string()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
}

#[test]
fn rejects_claimed_live_visibility_and_inconsistent_project_identity() {
    for (key, data) in [
        ("visibility", json!("public")),
        ("visibility", json!("private")),
        ("id", json!("github:123")),
        ("id", json!("fixture:")),
        ("id", json!(format!("fixture:{}", "a".repeat(101)))),
        ("id", json!("fixture:contains/slash")),
        ("full_name", json!("example/../demo-repo")),
        ("full_name", json!("elsewhere/demo-repo")),
    ] {
        let mut value = with_project();
        value["projects"][0][key] = data;
        reject(&value);
    }
}

#[test]
fn rejects_invalid_or_mismatched_canonical_links_without_echoing_them() {
    for url in [
        "http://github.com/example/demo-repo",
        "https://do-not-echo-this-secret@github.com/example/demo-repo",
        "https://github.com/example/demo-repo?token=do-not-echo-this-secret",
        "https://github.com/example/demo-repo#do-not-echo-this-secret",
        "https://github.com:444/example/demo-repo",
        "https://127.0.0.1/example/demo-repo",
        "https://git.internal/example/demo-repo",
        "https://example.com/example/demo-repo",
        "https://github.com/example/other-repo",
        "https://github.com/example%2fdemo-repo",
    ] {
        let mut value = with_project();
        value["projects"][0]["canonical_url"] = json!(url);
        reject(&value);
    }
}

#[test]
fn raw_github_paths_cannot_change_during_normalization() {
    let mut baseline = with_project();
    baseline["organizations"] = json!([{
        "id": "fixture:org-1", "login": "example-org", "canonical_url": "https://github.com/example-org"
    }]);
    for (project, org) in [
        ("./example/demo-repo", "./example-org"),
        ("discard/../example/demo-repo", "discard/../example-org"),
        (
            "discard/%2e%2E/example/demo-repo",
            "discard/%2e%2E/example-org",
        ),
    ] {
        let mut value = baseline.clone();
        value["projects"][0]["canonical_url"] = json!(format!("https://github.com/{project}"));
        reject(&value);
        let mut value = baseline.clone();
        value["organizations"][0]["canonical_url"] = json!(format!("https://github.com/{org}"));
        reject(&value);
    }

    let mut value = baseline;
    value["projects"][0]["canonical_url"] = json!("HTTPS://GitHub.COM:443/Example/Demo-Repo");
    value["organizations"][0]["canonical_url"] = json!("HTTPS://GitHub.COM:443/Example-Org");
    let decoded = serde_json::to_value(Snapshot::parse_json(&value.to_string()).unwrap()).unwrap();
    assert_eq!(
        decoded["projects"][0]["canonical_url"],
        "https://github.com/Example/Demo-Repo"
    );
    assert_eq!(
        decoded["organizations"][0]["canonical_url"],
        "https://github.com/Example-Org"
    );
}

#[test]
fn organization_link_uses_its_own_identity_not_the_subject() {
    let mut value = with_project();
    value["organizations"] = json!([{
        "id": "fixture:org-1", "login": "example-org", "canonical_url": "https://github.com/Example-Org"
    }]);
    let parsed = Snapshot::parse_json(&value.to_string()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
    value["organizations"][0]["login"] = json!("other-org");
    reject(&value);
}

#[test]
fn rejects_unknown_fields_without_echoing_keys_or_values() {
    for path in [
        "",
        "/subject",
        "/scope",
        "/projects/0",
        "/metrics",
        "/metrics/selected_repositories",
        "/quality",
    ] {
        let mut value = with_project();
        value.pointer_mut(path).unwrap()[SENTINEL] = json!(SENTINEL);
        reject(&value);
    }
    let mut value = fixture();
    value["quality"]["warnings"] = json!([SENTINEL]);
    reject(&value);
}

#[test]
fn absent_project_measurements_do_not_become_zero() {
    let mut value = with_project();
    let parsed = Snapshot::parse_json(&value.to_string()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
    let project = &mut value["projects"][0];
    project["stars"] = json!(0);
    project["forks"] = json!(0);
    project["language_bytes"] = json!({"Rust": 0, "TOML": u64::MAX});
    let parsed = Snapshot::parse_json(&value.to_string()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
}

#[test]
fn raw_language_byte_maps_reject_duplicate_keys() {
    let mut value = with_project();
    value["projects"][0]["language_bytes"] = json!({});
    let text = value.to_string();
    for key in [r#""Rust""#, r#""\u0052ust""#] {
        let duplicate = text.replacen(
            r#""language_bytes":{}"#,
            &format!(r#""language_bytes":{{"Rust":1,{key}:0}}"#),
            1,
        );
        assert_ne!(duplicate, text);
        reject_raw(&duplicate);
    }
}

#[test]
fn rejects_out_of_bounds_collections_and_language_maps() {
    let mut value = with_project();
    value["projects"] = json!(vec![value["projects"][0].clone(); 101]);
    reject(&value);

    let mut value = fixture();
    let org = json!({"id":"fixture:org-1", "login":"example-org", "canonical_url":"https://github.com/example-org"});
    value["organizations"] = json!(vec![org; 21]);
    reject(&value);

    let mut value = with_project();
    value["projects"][0]["language_bytes"] = json!({"": 5});
    reject(&value);
    value["projects"][0]["language_bytes"] = Value::Object(
        (0..32)
            .map(|index| (format!("Language {index}"), json!(1)))
            .collect(),
    );
    let decoded = Snapshot::parse_json(&value.to_string()).unwrap();
    assert_eq!(serde_json::to_value(decoded).unwrap(), value);
    value["projects"][0]["language_bytes"]["Language 32"] = json!(1);
    reject(&value);

    let mut value = fixture();
    value["quality"]["warnings"] = json!(vec!["missing_data"; 21]);
    reject(&value);
}

#[test]
fn metrics_keep_status_and_provenance_flat() {
    for metric in [
        json!({"status":"partial", "value":0, "source":"selected_projects", "unit":"repositories", "reason":"missing_data"}),
        json!({"status":"unavailable", "reason":"not_collected"}),
        json!({"status":"disabled"}),
    ] {
        let mut value = fixture();
        value["metrics"]["selected_repositories"] = metric;
        let parsed = Snapshot::parse_json(&value.to_string()).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), value);
    }
    for metric in [
        json!({"status":"available", "value":0, "source":"github", "unit":"repositories"}),
        json!({"status":"available", "value":0, "source":"selected_projects", "unit":"stars"}),
        json!({"status":"disabled", SENTINEL: SENTINEL}),
    ] {
        let mut value = fixture();
        value["metrics"]["selected_repositories"] = metric;
        reject(&value);
    }
}

#[test]
fn contributions_are_disabled_only_if_present() {
    let mut value = fixture();
    value["metrics"]["profile_contributions"] = json!({"status":"disabled"});
    let parsed = Snapshot::parse_json(&value.to_string()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), value);
    for invalid in [
        Value::Null,
        json!({"status":"available", "value":0}),
        json!({"status":"disabled", SENTINEL: SENTINEL}),
    ] {
        value["metrics"]["profile_contributions"] = invalid;
        reject(&value);
    }
}
