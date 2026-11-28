//! Fixed synthetic inputs for the offline demo. These never establish live public visibility.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use serde::{Deserialize, Serialize};
use time::{Date, Duration, Month};

use crate::{
    config::{Config, PrivacyMode},
    metrics::{self, DemoStats},
    snapshot::{CountSource, CountUnit, PublicProject, RepositoryCountMetric, Snapshot},
};

const RICH_CONFIG: &str = include_str!("../../../fixtures/rich/devsignal.toml");
const MINIMAL_CONFIG: &str = "schema_version = 1\n[profile]\nusername = 'example'\n";
const ADVERSARIAL_CONFIG: &str = "schema_version = 1\n[profile]\nusername = 'example'\n[projects]\ninclude = ['example/escape-test']\n";

#[derive(Clone, Copy, Debug)]
pub enum DemoCase {
    Minimal,
    Rich,
    Adversarial,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoError {
    InvalidConfig,
    InvalidSnapshot,
    InvalidCalendar,
    ConflictingIdentity,
    MetricOverflow,
}

impl fmt::Display for DemoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidConfig => "invalid demo configuration",
            Self::InvalidSnapshot => "invalid demo snapshot or scope",
            Self::InvalidCalendar => "invalid synthetic calendar",
            Self::ConflictingIdentity => "conflicting fixture identities",
            Self::MetricOverflow => "demo metric exceeds its numeric range",
        })
    }
}
impl std::error::Error for DemoError {}

pub struct DemoData {
    config_source: &'static str,
    pub config: Config,
    pub snapshot: Snapshot,
    pub stats: DemoStats,
    pub calendar: Option<DemoCalendar>,
}

impl DemoData {
    pub fn config_source(&self) -> &str {
        self.config_source
    }
    pub fn selected(&self) -> &[PublicProject] {
        &self.snapshot.projects
    }
    pub fn displayed(&self) -> impl Iterator<Item = &PublicProject> {
        self.selected()
            .iter()
            .take(self.config.projects.max_displayed as usize)
    }
}

pub fn load_demo(case: DemoCase) -> Result<DemoData, DemoError> {
    let (config, snapshot, calendar) = match case {
        DemoCase::Minimal => (
            MINIMAL_CONFIG,
            include_str!("../../../fixtures/minimal/snapshot.json"),
            None,
        ),
        DemoCase::Rich => (
            RICH_CONFIG,
            include_str!("../../../fixtures/rich/snapshot.json"),
            Some(include_str!("../../../fixtures/rich/calendar.json")),
        ),
        DemoCase::Adversarial => (
            ADVERSARIAL_CONFIG,
            include_str!("../../../fixtures/adversarial/snapshot.json"),
            None,
        ),
    };
    prepare_fixture(config, snapshot, calendar)
}

/// Normalize fixture data only. The CLI only supplies the bundled rich fixture.
pub fn prepare_fixture(
    config_source: &'static str,
    snapshot_source: &str,
    calendar_source: Option<&str>,
) -> Result<DemoData, DemoError> {
    let config = Config::parse(config_source).map_err(|_| DemoError::InvalidConfig)?;
    let mut snapshot =
        Snapshot::parse_json(snapshot_source).map_err(|_| DemoError::InvalidSnapshot)?;
    if config.privacy.mode != PrivacyMode::StrictPublic
        || config.projects.selection != snapshot.scope.selection
        || !config
            .profile
            .username
            .eq_ignore_ascii_case(&snapshot.subject.username)
    {
        return Err(DemoError::InvalidSnapshot);
    }
    let approved = lower_set(&config.projects.include);
    let denied = lower_set(&config.projects.exclude);
    let self_repo = format!("{0}/{0}", snapshot.subject.username.to_ascii_lowercase());
    snapshot.projects.retain(|project| {
        let name = project.full_name.to_ascii_lowercase();
        approved.contains(&name)
            && !denied.contains(&name)
            && !(config.projects.exclude_forks && project.is_fork)
            && !(config.projects.exclude_archived && project.archived)
            && !(config.projects.exclude_profile_repository && name == self_repo)
    });
    snapshot.projects = distinct(snapshot.projects, |row| (row.id.as_str(), &row.full_name))?;
    let featured = config
        .projects
        .featured
        .iter()
        .map(|entry| (entry.repo.to_ascii_lowercase(), entry))
        .collect::<BTreeMap<_, _>>();
    for project in &mut snapshot.projects {
        if let Some(entry) = featured.get(&project.full_name.to_ascii_lowercase()) {
            project.role = entry.role;
            project.lifecycle = entry.lifecycle;
        }
    }
    snapshot.projects.sort_by_cached_key(|project| {
        let name = project.full_name.to_ascii_lowercase();
        match featured.get(&name) {
            Some(entry) => (false, entry.order, Reverse(None), name),
            None => (
                true,
                0,
                Reverse(project.pushed_at.map(|date| date.as_datetime())),
                name,
            ),
        }
    });

    let organizations = lower_set(&config.organizations.include);
    snapshot.organizations.retain(|org| {
        config.organizations.fetch_metadata
            && organizations.contains(&org.login.to_ascii_lowercase())
    });
    snapshot.organizations = distinct(snapshot.organizations, |row| (row.id.as_str(), &row.login))?;
    snapshot
        .organizations
        .sort_by_cached_key(|org| org.login.to_ascii_lowercase());

    let stats = metrics::summarize(&config, &snapshot)?;
    snapshot.metrics.selected_repositories = if config.metrics.include_project_counts {
        RepositoryCountMetric::Available {
            value: stats.selected,
            source: CountSource::SelectedProjects,
            unit: CountUnit::Repositories,
        }
    } else {
        RepositoryCountMetric::Disabled
    };
    let calendar = calendar_source.map(DemoCalendar::parse_json).transpose()?;
    if calendar
        .as_ref()
        .is_some_and(|calendar| calendar.to > snapshot.as_of.as_datetime().date())
    {
        return Err(DemoError::InvalidCalendar);
    }
    Ok(DemoData {
        config_source,
        config,
        snapshot,
        stats,
        calendar,
    })
}

fn lower_set(values: &[String]) -> BTreeSet<String> {
    values
        .iter()
        .map(|value| value.to_ascii_lowercase())
        .collect()
}

fn distinct<T: Serialize>(
    rows: Vec<T>,
    identity: impl Fn(&T) -> (&str, &str),
) -> Result<Vec<T>, DemoError> {
    let mut by_id = BTreeMap::<String, Vec<u8>>::new();
    let mut names = BTreeSet::new();
    let mut result = Vec::new();
    for row in rows {
        let (id, name) = identity(&row);
        let id = id.to_ascii_lowercase();
        let encoded = serde_json::to_vec(&row).map_err(|_| DemoError::InvalidSnapshot)?;
        if let Some(previous) = by_id.get(&id) {
            if previous != &encoded {
                return Err(DemoError::ConflictingIdentity);
            }
            continue;
        }
        if !names.insert(name.to_ascii_lowercase()) {
            return Err(DemoError::ConflictingIdentity);
        }
        by_id.insert(id, encoded);
        result.push(row);
    }
    Ok(result)
}

#[derive(Debug)]
pub struct DemoCalendar {
    pub from: Date,
    pub to: Date,
    pub cells: Vec<CalendarCell>,
}

#[derive(Debug)]
pub struct CalendarCell {
    pub date: Date,
    pub week: usize,
    pub weekday: usize,
    pub count: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CalendarWire {
    from: String,
    to: String,
    days: Vec<CalendarDayWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CalendarDayWire {
    date: String,
    count: u64,
}

impl DemoCalendar {
    pub fn parse_json(input: &str) -> Result<Self, DemoError> {
        use DemoError::InvalidCalendar;
        if input.len() > 32 * 1024 {
            return Err(InvalidCalendar);
        }
        let input: CalendarWire = serde_json::from_str(input).map_err(|_| InvalidCalendar)?;
        let (from, to) = (iso_date(&input.from)?, iso_date(&input.to)?);
        let days = (to - from).whole_days() + 1;
        if !(1..=365).contains(&days) || input.days.len() > days as usize {
            return Err(InvalidCalendar);
        }
        let mut samples = BTreeMap::new();
        let mut previous = None;
        for sample in input.days {
            let date = iso_date(&sample.date)?;
            if !(from..=to).contains(&date) || previous.is_some_and(|last| date <= last) {
                return Err(InvalidCalendar);
            }
            previous = Some(date);
            samples.insert(date, sample.count);
        }
        let leading = usize::from(from.weekday().number_days_from_sunday());
        let mut cells = Vec::with_capacity(days as usize);
        for offset in 0..days {
            let date = from
                .checked_add(Duration::days(offset))
                .ok_or(InvalidCalendar)?;
            let index = offset as usize + leading;
            cells.push(CalendarCell {
                date,
                week: index / 7,
                weekday: index % 7,
                count: samples.get(&date).copied(),
            });
        }
        Ok(Self { from, to, cells })
    }
}

fn iso_date(text: &str) -> Result<Date, DemoError> {
    use DemoError::InvalidCalendar;
    let bytes = text.as_bytes();
    if bytes.len() != 10
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    {
        return Err(InvalidCalendar);
    }
    let year = text[..4].parse().map_err(|_| InvalidCalendar)?;
    let month = text[5..7]
        .parse::<u8>()
        .ok()
        .and_then(|m| Month::try_from(m).ok())
        .ok_or(InvalidCalendar)?;
    let day = text[8..].parse().map_err(|_| InvalidCalendar)?;
    Date::from_calendar_date(year, month, day).map_err(|_| InvalidCalendar)
}
