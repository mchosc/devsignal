//! Shared syntax checks. These do not contact a provider or resolve names.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};
use url::{Host, Url};

/// Checks the login syntax used for profile names and repository owners.
pub fn valid_login(value: &str) -> bool {
    (1..=39).contains(&value.len())
        && !value.starts_with('-')
        && !value.ends_with('-')
        && !value.contains("--")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub(crate) fn valid_repo_name(value: &str) -> bool {
    (1..=100).contains(&value.len())
        && !matches!(value, "." | "..")
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

pub(crate) fn parse_https_url(value: &str) -> Option<Url> {
    if value
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control() || ch == '\\')
    {
        return None;
    }
    let (scheme, rest) = value.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    // The URL parser can normalize malformed slashes and discard empty userinfo.
    if !scheme.eq_ignore_ascii_case("https") || authority.is_empty() || authority.contains('@') {
        return None;
    }
    let url = Url::parse(value).ok()?;
    if url.fragment().is_some() {
        return None;
    }
    let Host::Domain(host) = url.host()? else {
        return None;
    };
    let host = host.strip_suffix('.').unwrap_or(host);
    if !host.contains('.')
        || host.split('.').any(str::is_empty)
        || matches!(
            host.rsplit('.').next(),
            Some("localhost" | "local" | "internal" | "test" | "invalid")
        )
    {
        return None;
    }
    Some(url)
}

/// An opaque fixture identifier, not evidence of a live repository's visibility.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
#[schemars(with = "String", extend("pattern" = "^fixture:[A-Za-z0-9._-]{1,100}$"))]
pub struct RepositoryId(String);

impl RepositoryId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RepositoryId {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.strip_prefix("fixture:").is_some_and(|id| {
            (1..=100).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        }) {
            Ok(Self(value))
        } else {
            Err("invalid fixture identifier")
        }
    }
}

impl From<RepositoryId> for String {
    fn from(id: RepositoryId) -> Self {
        id.0
    }
}

/// An HTTPS display URL checked syntactically, without DNS or a network request.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
#[schemars(with = "String", extend("format" = "uri", "maxLength" = 2048))]
pub struct HttpsUrl(Url);

impl HttpsUrl {
    pub fn as_url(&self) -> &Url {
        &self.0
    }
}

impl TryFrom<String> for HttpsUrl {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        let url = parse_https_url(&value)
            .filter(|url| value.chars().count() <= 2048 && url.as_str().len() <= 2048);
        url.map(Self).ok_or("invalid HTTPS display URL")
    }
}

impl From<HttpsUrl> for String {
    fn from(url: HttpsUrl) -> Self {
        url.0.into()
    }
}

/// An RFC 3339 timestamp with canonical UTC `Z` spelling on the wire.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(try_from = "String")]
#[schemars(with = "String", extend("format" = "date-time", "pattern" = "Z$"))]
pub struct UtcTimestamp(OffsetDateTime);

impl UtcTimestamp {
    pub fn as_datetime(&self) -> OffsetDateTime {
        self.0
    }
}

impl TryFrom<String> for UtcTimestamp {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        const INVALID: &str = "expected a canonical UTC timestamp";
        if !value.ends_with('Z') {
            return Err(INVALID);
        }
        let instant = OffsetDateTime::parse(&value, &Rfc3339)
            .map_err(|_| INVALID)?
            .to_offset(UtcOffset::UTC);
        if instant.format(&Rfc3339).map_err(|_| INVALID)? == value {
            Ok(Self(instant))
        } else {
            Err(INVALID)
        }
    }
}

impl Serialize for UtcTimestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = self.0.format(&Rfc3339).map_err(serde::ser::Error::custom)?;
        serializer.serialize_str(&value)
    }
}
