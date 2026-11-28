//! Structural contracts, not substitutes for the Rust parsers' semantic checks.

use crate::{config::Config, snapshot::Snapshot};
use schemars::{Schema, generate::SchemaSettings};

/// Describes the JSON-compatible value shape of version 1 TOML configuration.
pub fn config_v1() -> Schema {
    SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<Config>()
}

/// Describes version 1 fixture JSON; the snapshot parser checks identity and URL semantics.
pub fn snapshot_v1() -> Schema {
    SchemaSettings::draft2020_12()
        .into_generator()
        .into_root_schema_for::<Snapshot>()
}
