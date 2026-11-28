//! Version 1 fixture wire contract. Decoding a snapshot never grants live export authority.

use crate::{
    config::{PrivacyMode, ProjectLifecycle, ProjectRole, ProjectSelection},
    domain::{HttpsUrl, RepositoryId, UtcTimestamp, valid_login, valid_repo_name},
};
use schemars::JsonSchema;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{
        Error as _, MapAccess, Visitor,
        value::{MapAccessDeserializer, StringDeserializer},
    },
};
use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt,
    marker::PhantomData,
};

const MAX_PROJECTS: usize = 100;
const MAX_ORGANIZATIONS: usize = 20;
const MAX_LANGUAGES: usize = 32;
const MAX_WARNINGS: usize = 20;

/// A candidate fixture snapshot, not provider evidence.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    #[schemars(extend("const" = 1))]
    pub schema_version: u32,
    pub provider: SnapshotProvider,
    pub as_of: UtcTimestamp,
    pub subject: PublicIdentity,
    pub scope: CollectionScope,
    #[schemars(extend("maxItems" = MAX_PROJECTS))]
    pub projects: Vec<PublicProject>,
    #[schemars(extend("maxItems" = MAX_ORGANIZATIONS))]
    pub organizations: Vec<PublicOrganization>,
    pub metrics: Metrics,
    pub quality: DataQuality,
}

// Decode into a private candidate so both entry points validate and redact before returning.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SnapshotWire {
    schema_version: u32,
    #[serde(deserialize_with = "enum_string")]
    provider: SnapshotProvider,
    as_of: UtcTimestamp,
    #[serde(deserialize_with = "object")]
    subject: PublicIdentity,
    #[serde(deserialize_with = "object")]
    scope: CollectionScope,
    #[serde(deserialize_with = "objects")]
    projects: Vec<PublicProject>,
    #[serde(deserialize_with = "objects")]
    organizations: Vec<PublicOrganization>,
    #[serde(deserialize_with = "object")]
    metrics: Metrics,
    #[serde(deserialize_with = "object")]
    quality: DataQuality,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotError {
    InvalidWire,
    UnsupportedVersion,
    InvalidSection(&'static str),
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWire => formatter.write_str("invalid snapshot wire data"),
            Self::UnsupportedVersion => {
                formatter.write_str("unsupported snapshot schema_version (expected 1)")
            }
            Self::InvalidSection(section) => write!(formatter, "invalid snapshot {section}"),
        }
    }
}

impl std::error::Error for SnapshotError {}

impl Snapshot {
    /// Parses and validates a fixture without performing I/O or trusting its provenance.
    pub fn parse_json(input: &str) -> Result<Self, SnapshotError> {
        let wire = serde_json::from_str::<WireObject<SnapshotWire>>(input)
            .map_err(|_| SnapshotError::InvalidWire)?;
        wire.0.try_into()
    }
}

impl<'de> Deserialize<'de> for Snapshot {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let wire: SnapshotWire =
            object(deserializer).map_err(|_| D::Error::custom(SnapshotError::InvalidWire))?;
        wire.try_into().map_err(D::Error::custom)
    }
}

impl TryFrom<SnapshotWire> for Snapshot {
    type Error = SnapshotError;

    fn try_from(wire: SnapshotWire) -> Result<Self, Self::Error> {
        use SnapshotError::{InvalidSection, UnsupportedVersion};
        if wire.schema_version != 1 {
            return Err(UnsupportedVersion);
        }
        if !wire.scope.demo || wire.scope.privacy_mode != PrivacyMode::StrictPublic {
            return Err(InvalidSection("scope: expected a strict public demo"));
        }
        if !valid_login(&wire.subject.username)
            || !valid_text(&wire.subject.display_name, 80)
            || wire.subject.display_name.trim().is_empty()
        {
            return Err(InvalidSection("subject: invalid login or display name"));
        }
        if wire.projects.len() > MAX_PROJECTS || !wire.projects.iter().all(PublicProject::valid) {
            return Err(InvalidSection(
                "projects: invalid project or collection size",
            ));
        }
        if wire.organizations.len() > MAX_ORGANIZATIONS
            || !wire.organizations.iter().all(|org| {
                valid_login(&org.login) && github_identity(&org.canonical_url, &org.login)
            })
        {
            return Err(InvalidSection(
                "organizations: invalid organization or collection size",
            ));
        }
        if wire.quality.warnings.len() > MAX_WARNINGS {
            return Err(InvalidSection("quality: too many warnings"));
        }
        Ok(Self {
            schema_version: wire.schema_version,
            provider: wire.provider,
            as_of: wire.as_of,
            subject: wire.subject,
            scope: wire.scope,
            projects: wire.projects,
            organizations: wire.organizations,
            metrics: wire.metrics,
            quality: wire.quality,
        })
    }
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotProvider {
    Fixture,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectVisibility {
    PublicFixture,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicIdentity {
    pub username: String,
    pub display_name: String,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicProject {
    pub id: RepositoryId,
    pub full_name: String,
    #[serde(deserialize_with = "canonical_url")]
    pub canonical_url: HttpsUrl,
    #[serde(deserialize_with = "enum_string")]
    pub visibility: ProjectVisibility,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary_language: Option<String>,
    #[serde(
        default,
        deserialize_with = "language_bytes",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(extend("maxProperties" = MAX_LANGUAGES))]
    pub language_bytes: Option<BTreeMap<String, u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stars: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forks: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pushed_at: Option<UtcTimestamp>,
    pub archived: bool,
    pub is_fork: bool,
    #[serde(deserialize_with = "enum_string")]
    pub lifecycle: ProjectLifecycle,
    #[serde(
        default,
        deserialize_with = "optional_enum_string",
        skip_serializing_if = "Option::is_none"
    )]
    pub role: Option<ProjectRole>,
}

impl PublicProject {
    fn valid(&self) -> bool {
        valid_full_name(&self.full_name)
            && github_identity(&self.canonical_url, &self.full_name)
            && self
                .description
                .as_deref()
                .is_none_or(|text| valid_text(text, 300))
            && self.primary_language.as_deref().is_none_or(valid_language)
    }
}

fn valid_full_name(value: &str) -> bool {
    value
        .split_once('/')
        .is_some_and(|(owner, repo)| valid_login(owner) && valid_repo_name(repo))
}

fn canonical_url<'de, D: Deserializer<'de>>(deserializer: D) -> Result<HttpsUrl, D::Error> {
    let raw = String::deserialize(deserializer)?;
    // Check the raw path before Url can remove dot segments, including percent-encoded ones.
    let path = raw
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'));
    if !path.is_some_and(|(_, name)| valid_login(name) || valid_full_name(name)) {
        return Err(D::Error::custom("invalid canonical URL path"));
    }
    HttpsUrl::try_from(raw).map_err(D::Error::custom)
}

fn github_identity(url: &HttpsUrl, identity: &str) -> bool {
    let url = url.as_url();
    url.host_str() == Some("github.com")
        && url.port().is_none()
        && url.query().is_none()
        && url
            .path()
            .strip_prefix('/')
            .is_some_and(|path| path.eq_ignore_ascii_case(identity))
}

fn valid_text(value: &str, max_chars: usize) -> bool {
    value.chars().count() <= max_chars && !value.chars().any(char::is_control)
}

fn valid_language(value: &str) -> bool {
    !value.trim().is_empty() && valid_text(value, 80)
}

fn language_bytes<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<BTreeMap<String, u64>>, D::Error> {
    struct LanguageBytes(BTreeMap<String, u64>);

    impl<'de> Deserialize<'de> for LanguageBytes {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct LanguageVisitor;

            impl<'de> Visitor<'de> for LanguageVisitor {
                type Value = LanguageBytes;

                fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                    formatter.write_str("an object of language byte counts")
                }

                fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                    let mut languages = BTreeMap::new();
                    while let Some(key) = map.next_key::<String>()? {
                        if languages.len() == MAX_LANGUAGES || !valid_language(&key) {
                            return Err(A::Error::custom(
                                "invalid language name or too many languages",
                            ));
                        }
                        let Entry::Vacant(entry) = languages.entry(key) else {
                            return Err(A::Error::custom("duplicate language name"));
                        };
                        entry.insert(map.next_value()?);
                    }
                    Ok(LanguageBytes(languages))
                }
            }

            deserializer.deserialize_map(LanguageVisitor)
        }
    }

    let bytes = Option::<LanguageBytes>::deserialize(deserializer)?;
    Ok(bytes.map(|bytes| bytes.0))
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicOrganization {
    pub id: RepositoryId,
    pub login: String,
    #[serde(deserialize_with = "canonical_url")]
    pub canonical_url: HttpsUrl,
}

/// This milestone only decodes strict-public demos; aggregate opt-in is future work.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CollectionScope {
    #[serde(deserialize_with = "enum_string")]
    #[schemars(extend("const" = "strict_public"))]
    pub privacy_mode: PrivacyMode,
    #[serde(deserialize_with = "enum_string")]
    pub selection: ProjectSelection,
    #[schemars(extend("const" = true))]
    pub demo: bool,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataQuality {
    pub complete: bool,
    #[serde(deserialize_with = "enum_strings")]
    #[schemars(extend("maxItems" = MAX_WARNINGS))]
    pub warnings: Vec<WarningCode>,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WarningCode {
    MissingData,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CompletenessReason {
    MissingData,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum UnavailableReason {
    NotCollected,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "status", deny_unknown_fields)]
pub enum Availability<T> {
    Available {
        value: T,
    },
    Partial {
        value: T,
        #[serde(deserialize_with = "enum_string")]
        reason: CompletenessReason,
    },
    Unavailable {
        #[serde(deserialize_with = "enum_string")]
        reason: UnavailableReason,
    },
    #[serde(deserialize_with = "empty_status")]
    Disabled,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Metrics {
    #[serde(deserialize_with = "object")]
    pub selected_repositories: RepositoryCountMetric,
    #[serde(
        default,
        deserialize_with = "present_contributions",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "ProfileContributions")]
    pub profile_contributions: Option<ProfileContributions>,
}

// Keep the status-specific fields flat; Serde flatten and deny_unknown_fields don't mix.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "status", deny_unknown_fields)]
pub enum RepositoryCountMetric {
    Available {
        value: u64,
        #[serde(deserialize_with = "enum_string")]
        source: CountSource,
        #[serde(deserialize_with = "enum_string")]
        unit: CountUnit,
    },
    Partial {
        value: u64,
        #[serde(deserialize_with = "enum_string")]
        source: CountSource,
        #[serde(deserialize_with = "enum_string")]
        unit: CountUnit,
        #[serde(deserialize_with = "enum_string")]
        reason: CompletenessReason,
    },
    Unavailable {
        #[serde(deserialize_with = "enum_string")]
        reason: UnavailableReason,
    },
    #[serde(deserialize_with = "empty_status")]
    Disabled,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CountSource {
    SelectedProjects,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CountUnit {
    Repositories,
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", tag = "status", deny_unknown_fields)]
pub enum ProfileContributions {
    #[serde(deserialize_with = "empty_status")]
    Disabled,
}

fn present_contributions<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ProfileContributions>, D::Error> {
    object(deserializer).map(Some)
}

// Derived struct visitors also accept positional arrays; the snapshot wire uses named fields only.
struct WireObject<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for WireObject<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = WireObject<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a snapshot object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(WireObject)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

fn object<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<T, D::Error> {
    WireObject::deserialize(deserializer).map(|object| object.0)
}

fn objects<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let objects = Vec::<WireObject<T>>::deserialize(deserializer)?;
    Ok(objects.into_iter().map(|object| object.0).collect())
}

// An externally tagged unit enum otherwise accepts an object as well as its string label.
struct EnumString<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for EnumString<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        enum_string(deserializer).map(Self)
    }
}

fn enum_string<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    T::deserialize(StringDeserializer::new(String::deserialize(deserializer)?))
}

fn optional_enum_string<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let label = Option::<EnumString<T>>::deserialize(deserializer)?;
    Ok(label.map(|label| label.0))
}

fn enum_strings<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let labels = Vec::<EnumString<T>>::deserialize(deserializer)?;
    Ok(labels.into_iter().map(|label| label.0).collect())
}

// Internally tagged unit variants otherwise ignore leftover fields in Serde.
fn empty_status<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}

    Empty::deserialize(deserializer).map(|_| ())
}
