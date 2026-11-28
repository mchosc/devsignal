use std::collections::BTreeMap;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{RenderError, json_bytes};

#[derive(Serialize)]
struct Manifest<'a> {
    schema_version: u32,
    engine_version: &'static str,
    demo: bool,
    config_sha256: String,
    files: Vec<FileEntry<'a>>,
}

#[derive(Serialize)]
struct FileEntry<'a> {
    path: &'a str,
    size_bytes: usize,
    sha256: String,
}

pub fn build(files: &BTreeMap<String, Vec<u8>>, config: &str) -> Result<Vec<u8>, RenderError> {
    json_bytes(&Manifest {
        schema_version: 1,
        engine_version: env!("CARGO_PKG_VERSION"),
        demo: true,
        config_sha256: hash(config.as_bytes()),
        files: files
            .iter()
            .map(|(path, bytes)| FileEntry {
                path,
                size_bytes: bytes.len(),
                sha256: hash(bytes),
            })
            .collect(),
    })
}

fn hash(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        text.push(char::from(HEX[usize::from(byte >> 4)]));
        text.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    text
}
