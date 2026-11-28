//! The version 1 configuration contract and its explicit defaults.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;

mod validate;

pub use validate::{output_paths_overlap, safe_output_path};

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    pub profile: Profile,
    #[serde(default)]
    pub provider: Provider,
    #[serde(default)]
    pub organizations: Organizations,
    #[serde(default)]
    pub projects: Projects,
    #[serde(default)]
    pub technology: Technology,
    #[serde(default)]
    pub privacy: Privacy,
    #[serde(default)]
    pub metrics: MetricsConfig,
    #[serde(default)]
    pub modules: Modules,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub research: Research,
    #[serde(default)]
    pub output: Output,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    InvalidToml {
        line: Option<usize>,
    },
    UnsupportedVersion,
    Field {
        field: &'static str,
        rule: &'static str,
    },
}

impl Config {
    /// Parses and validates version 1 TOML without performing I/O.
    pub fn parse(input: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(input).map_err(|error| ConfigError::InvalidToml {
            line: error
                .span()
                .and_then(|span| input.as_bytes().get(..span.start))
                .map(|prefix| 1 + prefix.iter().filter(|&&byte| byte == b'\n').count()),
        })?;
        if config.schema_version != 1 {
            return Err(ConfigError::UnsupportedVersion);
        }
        validate::validate(&config)?;
        Ok(config)
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToml { line: Some(line) } => {
                write!(formatter, "invalid configuration TOML at line {line}")
            }
            Self::InvalidToml { line: None } => formatter.write_str("invalid configuration TOML"),
            Self::UnsupportedVersion => {
                formatter.write_str("unsupported configuration schema_version (expected 1)")
            }
            Self::Field { field, rule } => write!(formatter, "invalid {field}: {rule}"),
        }
    }
}

impl std::error::Error for ConfigError {}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub username: String,
    pub display_name: Option<String>,
    pub headline: Option<String>,
    pub bio: Option<String>,
    pub philosophy: Option<String>,
    #[serde(default = "default_locale")]
    pub locale: String,
    #[serde(default)]
    pub links: Vec<ProfileLink>,
}

fn default_locale() -> String {
    "en".into()
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProfileLink {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Provider {
    pub kind: ProviderKind,
    pub request_timeout_seconds: u32,
    pub max_requests_per_run: u32,
    pub max_pages_per_listing: u32,
    pub max_retries: u32,
    pub max_total_retry_seconds: u32,
}

impl Default for Provider {
    fn default() -> Self {
        Self {
            kind: ProviderKind::Github,
            request_timeout_seconds: 20,
            max_requests_per_run: 160,
            max_pages_per_listing: 10,
            max_retries: 3,
            max_total_retry_seconds: 120,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    Github,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Organizations {
    pub include: Vec<String>,
    pub fetch_metadata: bool,
}

impl Default for Organizations {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            fetch_metadata: true,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Projects {
    pub selection: ProjectSelection,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub featured: Vec<FeaturedProject>,
    pub max_selected: u32,
    pub max_displayed: u32,
    pub exclude_forks: bool,
    pub exclude_archived: bool,
    pub exclude_profile_repository: bool,
}

impl Default for Projects {
    fn default() -> Self {
        Self {
            selection: ProjectSelection::Explicit,
            include: Vec::new(),
            exclude: Vec::new(),
            featured: Vec::new(),
            max_selected: 20,
            max_displayed: 8,
            exclude_forks: true,
            exclude_archived: true,
            exclude_profile_repository: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectSelection {
    Explicit,
    Discover,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FeaturedProject {
    pub repo: String,
    pub role: Option<ProjectRole>,
    #[serde(default)]
    pub lifecycle: ProjectLifecycle,
    #[serde(default)]
    pub order: i32,
    pub label: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRole {
    Maintainer,
    Contributor,
    Founder,
    Collaborator,
    Other,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectLifecycle {
    Active,
    Maintained,
    Experiment,
    Archived,
    #[default]
    Unspecified,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Technology {
    pub curated: Vec<String>,
    pub max_languages: u32,
    pub include_other: bool,
}

impl Default for Technology {
    fn default() -> Self {
        Self {
            curated: Vec::new(),
            max_languages: 8,
            include_other: true,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Privacy {
    pub mode: PrivacyMode,
    pub include_public_snapshot: bool,
    pub include_contact_email: bool,
    pub allow_custom_theme_paths: bool,
}

impl Default for Privacy {
    fn default() -> Self {
        Self {
            mode: PrivacyMode::StrictPublic,
            include_public_snapshot: false,
            include_contact_email: false,
            allow_custom_theme_paths: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyMode {
    StrictPublic,
    PublicProfileAggregate,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct MetricsConfig {
    pub window_days: u32,
    pub include_language_bytes: bool,
    pub include_project_counts: bool,
    pub include_contribution_calendar: bool,
    pub include_releases: bool,
}

impl Default for MetricsConfig {
    fn default() -> Self {
        Self {
            window_days: 365,
            include_language_bytes: true,
            include_project_counts: true,
            include_contribution_calendar: false,
            include_releases: false,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Modules {
    pub identity: bool,
    pub projects: bool,
    pub organizations: bool,
    pub technology: bool,
    pub telemetry: bool,
    pub contributions: bool,
    pub constellation: bool,
    pub timeline: bool,
    pub research: bool,
    pub order: Vec<Module>,
}

impl Default for Modules {
    fn default() -> Self {
        Self {
            identity: true,
            projects: true,
            organizations: true,
            technology: true,
            telemetry: true,
            contributions: false,
            constellation: false,
            timeline: false,
            research: false,
            order: Module::ALL.to_vec(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    Identity,
    Projects,
    Organizations,
    Technology,
    Telemetry,
    Contributions,
    Constellation,
    Timeline,
    Research,
}

impl Module {
    const ALL: [Self; 9] = [
        Self::Identity,
        Self::Projects,
        Self::Organizations,
        Self::Technology,
        Self::Telemetry,
        Self::Contributions,
        Self::Constellation,
        Self::Timeline,
        Self::Research,
    ];
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub name: ThemeName,
    pub variant: ThemeVariant,
    pub accent: Option<String>,
    pub reduced_motion: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: ThemeName::CommandCentre,
            variant: ThemeVariant::Both,
            accent: None,
            reduced_motion: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
pub enum ThemeName {
    #[serde(rename = "command-centre")]
    CommandCentre,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ThemeVariant {
    Both,
    Light,
    Dark,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Research {
    pub entries: Vec<ResearchEntry>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ResearchEntry {
    pub title: String,
    pub summary: String,
    pub status: ResearchStatus,
    pub url: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResearchStatus {
    Exploring,
    Building,
    Published,
    Paused,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    pub readme: bool,
    pub svg: bool,
    pub json: bool,
    pub website: bool,
    pub profile_template: String,
    pub managed_assets: String,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            readme: true,
            svg: true,
            json: true,
            website: false,
            profile_template: "profile/README.template.md".into(),
            managed_assets: "assets/devsignal".into(),
        }
    }
}
