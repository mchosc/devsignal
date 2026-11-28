//! Only rounded, allowlisted information crosses the activity publication boundary.

use std::{cmp::Reverse, collections::BTreeSet};

use serde::{Deserialize, Serialize};

use crate::activity::{Language, Overflow, Totals, percentages};

pub const MAX_SUMMARY_BYTES: usize = 16 * 1024;

const LABELS: &[Language] = &[
    Language::C,
    Language::Cpp,
    Language::Css,
    Language::Go,
    Language::Html,
    Language::Java,
    Language::JavaScript,
    Language::Kotlin,
    Language::Php,
    Language::Python,
    Language::Ruby,
    Language::Rust,
    Language::Shell,
    Language::Sql,
    Language::Swift,
    Language::TypeScript,
    Language::Vue,
];

pub struct ActivitySummary(WireSummary);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSummary {
    schema_version: u8,
    recognized_percent: u8,
    languages: Vec<Row>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Row {
    language: String,
    percent: u8,
}

impl Row {
    fn order(&self) -> (Reverse<u8>, &str) {
        (Reverse(self.percent), &self.language)
    }
}

impl ActivitySummary {
    pub(crate) fn from_counts(totals: &Totals) -> Result<Option<Self>, Overflow> {
        let mut recognized = totals.clone();
        let unknown = recognized.remove(&Language::Unclassified).unwrap_or(0);
        let known = recognized
            .values()
            .try_fold(0u128, |sum, &count| sum.checked_add(count))
            .ok_or(Overflow)?;
        if known == 0 {
            return Ok(None);
        }
        let total = known.checked_add(unknown).ok_or(Overflow)?;
        let covered = known
            .checked_mul(100)
            .and_then(|scaled| scaled.checked_add(total / 2))
            .ok_or(Overflow)?
            / total;
        let mut languages = percentages(&recognized)?
            .into_iter()
            .filter(|share| share.percent != 0)
            .map(|share| Row {
                language: share.language.label().to_owned(),
                percent: share.percent,
            })
            .collect::<Vec<_>>();
        languages.sort_unstable_by(|a, b| a.order().cmp(&b.order()));
        Ok(Some(Self(WireSummary {
            schema_version: 1,
            recognized_percent: covered as u8,
            languages,
        })))
    }

    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_SUMMARY_BYTES {
            return None;
        }
        // Struct deserialization also accepts positional arrays. Check objects separately,
        // then deserialize the original bytes to retain duplicate-key rejection.
        let shape: serde_json::Value = serde_json::from_slice(bytes).ok()?;
        let rows = shape.as_object()?.get("languages")?.as_array()?;
        if !rows.iter().all(serde_json::Value::is_object) {
            return None;
        }
        let summary: WireSummary = serde_json::from_slice(bytes).ok()?;
        if summary.schema_version != 1
            || summary.recognized_percent > 100
            || !(1..=LABELS.len()).contains(&summary.languages.len())
        {
            return None;
        }
        let mut names = BTreeSet::new();
        let mut total = 0u16;
        for row in &summary.languages {
            if !LABELS.iter().any(|label| label.label() == row.language)
                || !names.insert(&row.language)
                || !(1..=100).contains(&row.percent)
            {
                return None;
            }
            total += u16::from(row.percent);
        }
        if total != 100
            || !summary
                .languages
                .windows(2)
                .all(|pair| pair[0].order() < pair[1].order())
        {
            return None;
        }
        Some(Self(summary))
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        let mut bytes = serde_json::to_vec_pretty(&self.0)?;
        bytes.push(b'\n');
        Ok(bytes)
    }

    pub fn recognized_percent(&self) -> u8 {
        self.0.recognized_percent
    }

    pub fn languages(&self) -> impl ExactSizeIterator<Item = (&str, u8)> {
        self.0
            .languages
            .iter()
            .map(|row| (row.language.as_str(), row.percent))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiny_known_share_retains_exact_language_distribution() {
        let counts = Totals::from([
            (Language::Unclassified, 997),
            (Language::Rust, 1),
            (Language::Python, 2),
        ]);
        let summary = ActivitySummary::from_counts(&counts).unwrap().unwrap();
        assert_eq!(summary.recognized_percent(), 0);
        assert_eq!(
            summary.languages().collect::<Vec<_>>(),
            [("Python", 67), ("Rust", 33)]
        );
        assert!(ActivitySummary::parse(&summary.canonical_bytes().unwrap()).is_some());
    }
}
