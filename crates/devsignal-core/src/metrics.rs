//! Scope-labelled measurements over the selected fixture repositories.

use std::{cmp::Reverse, collections::BTreeMap};

use time::Duration;

use crate::{
    config::Config,
    demo::DemoError,
    snapshot::{Availability, CompletenessReason, PublicProject, Snapshot, UnavailableReason},
};

pub struct DemoStats {
    pub selected: u64,
    pub represented: u64,
    pub recently_pushed: Availability<u64>,
    pub stars: Availability<u64>,
    pub languages: Option<LanguageMix>,
}

pub struct LanguageMix {
    pub rows: Vec<LanguageRow>,
    pub measured: usize,
    pub selected: usize,
    pub total_bytes: u128,
    pub omitted_tenths: u16,
}

pub struct LanguageRow {
    pub label: String,
    pub bytes: u128,
    pub tenths: u16,
}

pub(crate) fn summarize(config: &Config, snapshot: &Snapshot) -> Result<DemoStats, DemoError> {
    let projects = &snapshot.projects;
    let as_of = snapshot.as_of.as_datetime();
    let start = as_of
        .checked_sub(Duration::days(i64::from(config.metrics.window_days)))
        .ok_or(DemoError::MetricOverflow)?;
    let recently_pushed = if config.metrics.include_project_counts {
        available_sum(projects, |project| {
            project
                .pushed_at
                .map(|date| u64::from((start..=as_of).contains(&date.as_datetime())))
        })?
    } else {
        Availability::Disabled
    };
    let stars = available_sum(projects, |project| project.stars)?;
    let languages = config
        .metrics
        .include_language_bytes
        .then(|| {
            language_mix(
                projects,
                config.technology.max_languages as usize,
                config.technology.include_other,
            )
        })
        .transpose()?;
    Ok(DemoStats {
        selected: projects.len() as u64,
        represented: snapshot.organizations.len() as u64,
        recently_pushed,
        stars,
        languages,
    })
}

fn available_sum(
    projects: &[PublicProject],
    measure: impl Fn(&PublicProject) -> Option<u64>,
) -> Result<Availability<u64>, DemoError> {
    let (mut value, mut collected) = (0_u64, 0);
    for project in projects {
        if let Some(measured) = measure(project) {
            value = value
                .checked_add(measured)
                .ok_or(DemoError::MetricOverflow)?;
            collected += 1;
        }
    }
    Ok(if collected == projects.len() {
        Availability::Available { value }
    } else if collected == 0 {
        Availability::Unavailable {
            reason: UnavailableReason::NotCollected,
        }
    } else {
        Availability::Partial {
            value,
            reason: CompletenessReason::MissingData,
        }
    })
}

/// Aggregate whole-repository language bytes and round to tenths of a percent.
pub fn language_mix(
    projects: &[PublicProject],
    max: usize,
    include_other: bool,
) -> Result<LanguageMix, DemoError> {
    let mut measured = 0;
    let mut total_bytes = 0_u128;
    let mut totals = BTreeMap::<String, u128>::new();
    for project in projects {
        let Some(languages) = &project.language_bytes else {
            continue;
        };
        measured += 1;
        for (name, count) in languages {
            let bytes = u128::from(*count);
            let entry = totals.entry(name.clone()).or_default();
            *entry = entry.checked_add(bytes).ok_or(DemoError::MetricOverflow)?;
            total_bytes = total_bytes
                .checked_add(bytes)
                .ok_or(DemoError::MetricOverflow)?;
        }
    }
    let mut mix = LanguageMix {
        rows: Vec::new(),
        measured,
        selected: projects.len(),
        total_bytes,
        omitted_tenths: 0,
    };
    if total_bytes == 0 {
        return Ok(mix);
    }

    let mut totals = totals
        .into_iter()
        .filter(|(_, bytes)| *bytes > 0)
        .collect::<Vec<_>>();
    totals.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let visible = totals.len().min(max);
    let has_overflow = totals.len() > visible;
    if has_overflow {
        let overflow = totals
            .drain(visible..)
            .try_fold(0_u128, |sum, (_, bytes)| sum.checked_add(bytes))
            .ok_or(DemoError::MetricOverflow)?;
        totals.push(("Other languages".into(), overflow));
    }
    let mut remainders = Vec::with_capacity(totals.len());
    for (label, bytes) in totals {
        let scaled = bytes.checked_mul(1000).ok_or(DemoError::MetricOverflow)?;
        let tenths = u16::try_from(scaled / total_bytes).map_err(|_| DemoError::MetricOverflow)?;
        remainders.push(scaled % total_bytes);
        mix.rows.push(LanguageRow {
            label,
            bytes,
            tenths,
        });
    }
    let mut rounding_order = (0..mix.rows.len()).collect::<Vec<_>>();
    rounding_order.sort_by_key(|&i| (Reverse(remainders[i]), &mix.rows[i].label, i));
    let remaining = 1000 - mix.rows.iter().map(|row| row.tenths).sum::<u16>();
    for index in rounding_order.into_iter().take(usize::from(remaining)) {
        mix.rows[index].tenths += 1;
    }
    if has_overflow
        && !include_other
        && let Some(omitted) = mix.rows.pop()
    {
        mix.omitted_tenths = omitted.tenths;
    }
    Ok(mix)
}
