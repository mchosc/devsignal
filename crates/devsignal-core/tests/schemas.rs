use devsignal_core::schema::{config_v1, snapshot_v1};
use serde_json::Value;
use std::{fs, path::Path};

#[test]
fn schemas_match_committed_values() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas");
    for (filename, schema) in [
        ("config-v1.schema.json", config_v1()),
        ("snapshot-v1.schema.json", snapshot_v1()),
    ] {
        let text = fs::read_to_string(root.join(filename))
            .unwrap_or_else(|error| panic!("committed schema missing: {filename}: {error}"));
        let committed: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            committed,
            serde_json::to_value(schema).unwrap(),
            "schema drift: {filename}"
        );
    }
}

#[test]
fn snapshot_schema_disallows_arbitrary_metadata() {
    let schema = serde_json::to_value(snapshot_v1()).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["additionalProperties"], false);
    for name in [
        "PublicIdentity",
        "CollectionScope",
        "PublicProject",
        "PublicOrganization",
        "Metrics",
        "DataQuality",
    ] {
        assert_eq!(
            schema["$defs"][name]["additionalProperties"], false,
            "{name}"
        );
    }
    for variant in schema["$defs"]["RepositoryCountMetric"]["oneOf"]
        .as_array()
        .unwrap()
    {
        assert_eq!(variant["additionalProperties"], false);
    }
}
