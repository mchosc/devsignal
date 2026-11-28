//! Pure rendering for the offline demo and validated activity summaries.

use std::{collections::BTreeMap, fmt};

use devsignal_core::demo::DemoData;
use serde::Serialize;

mod html;
mod manifest;
mod markdown;
mod modules;
mod svg;
mod theme;

pub use svg::{SVG_MAX_BYTES, activity_chart, validate_svg};

pub const MANIFEST_PATH: &str = "assets/devsignal/manifest.json";
pub const PREVIEW_PATH: &str = "preview/index.html";
pub const MAX_ARTIFACT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderError {
    Svg,
    Limits,
    Serialize,
    Fixture,
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Svg => "SVG failed restricted-format validation",
            Self::Limits => "demo output exceeds its size or layout limit",
            Self::Serialize => "could not serialize demo output",
            Self::Fixture => "demo has invalid fixture provenance",
        })
    }
}
impl std::error::Error for RenderError {}

pub struct ArtifactSet(BTreeMap<String, Vec<u8>>);

impl ArtifactSet {
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.0
    }
}

pub fn render_demo(demo: &DemoData) -> Result<ArtifactSet, RenderError> {
    if !demo.snapshot.scope.demo {
        return Err(RenderError::Fixture);
    }
    let view = modules::View::new(demo);
    let pictures = if demo.config.output.svg {
        theme::variants(demo.config.theme.variant)
    } else {
        &[]
    };
    let mut files = BTreeMap::new();
    for &variant in pictures {
        let colors = theme::Palette::new(variant, demo.config.theme.accent.as_deref());
        if view.banner {
            files.insert(asset("banner", variant), svg::banner(&view, &colors)?);
        }
        for section in &view.sections {
            if let Some(data) = svg::panel(section, &colors)? {
                files.insert(asset(section.id, variant), data);
            }
        }
    }
    if demo.config.output.readme {
        let readme = markdown::document(&view, pictures).into_bytes();
        if readme.len() > 40 * 1024 {
            return Err(RenderError::Limits);
        }
        files.insert("README.md".into(), readme);
    }
    if demo.config.output.json {
        files.insert("snapshot.json".into(), json_bytes(&demo.snapshot)?);
    }
    files.insert(
        PREVIEW_PATH.into(),
        html::document(&view, pictures).into_bytes(),
    );
    let manifest = manifest::build(&files, demo.config_source())?;
    files.insert(MANIFEST_PATH.into(), manifest);
    if files.values().map(Vec::len).sum::<usize>() > MAX_ARTIFACT_BYTES {
        return Err(RenderError::Limits);
    }
    Ok(ArtifactSet(files))
}

fn asset(stem: &str, variant: theme::Variant) -> String {
    format!("assets/devsignal/{stem}-{}.svg", variant.name())
}

fn json_bytes(value: &impl Serialize) -> Result<Vec<u8>, RenderError> {
    let mut data = serde_json::to_vec_pretty(value).map_err(|_| RenderError::Serialize)?;
    data.push(b'\n');
    Ok(data)
}
