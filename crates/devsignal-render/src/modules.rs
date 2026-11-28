use std::borrow::Cow;

use devsignal_core::{
    config::{Module, ProjectLifecycle, ProjectRole, ResearchStatus},
    demo::{DemoCalendar, DemoData},
    domain::HttpsUrl,
    metrics::LanguageMix,
    snapshot::Availability,
};

pub struct View<'a> {
    pub banner: bool,
    pub name: &'a str,
    pub login: &'a str,
    pub headline: &'a str,
    pub biography: Option<&'a str>,
    pub philosophy: Option<&'a str>,
    pub links: Vec<Row>,
    pub sections: Vec<Section<'a>>,
}

pub struct Section<'a> {
    pub id: &'static str,
    pub title: &'static str,
    pub note: String,
    pub content: Content<'a>,
}

pub enum Content<'a> {
    Projects(Vec<Row>),
    Organizations(Vec<Row>),
    Technology {
        mix: Option<&'a LanguageMix>,
        curated: &'a [String],
    },
    Telemetry(Vec<Metric>),
    Calendar(&'a DemoCalendar),
    Research(Vec<Row>),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub note: String,
    pub href: Option<String>,
}

impl Row {
    fn plain(title: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            detail: detail.into(),
            note: String::new(),
            href: None,
        }
    }
}

pub struct Metric {
    pub label: &'static str,
    pub value: String,
    pub state: &'static str,
}

impl<'a> View<'a> {
    pub fn new(demo: &'a DemoData) -> Self {
        let profile = &demo.config.profile;
        let links = profile
            .links
            .iter()
            .filter_map(|link| {
                let href = checked_href(&link.url)?;
                Some(Row {
                    href: Some(href),
                    ..Row::plain(&link.label, "")
                })
            })
            .collect();
        let mut sections: Vec<_> = demo
            .config
            .modules
            .order
            .iter()
            .filter_map(|module| section(*module, demo))
            .collect();
        if demo.calendar.is_some()
            && !sections.iter().any(|section| section.id == "contributions")
            && let Some(calendar) = calendar_section(demo)
        {
            sections.push(calendar);
        }
        Self {
            banner: demo.config.modules.identity,
            name: profile
                .display_name
                .as_deref()
                .unwrap_or(&demo.snapshot.subject.display_name),
            login: &demo.snapshot.subject.username,
            headline: profile
                .headline
                .as_deref()
                .unwrap_or("A synthetic developer portfolio"),
            biography: profile.bio.as_deref(),
            philosophy: profile.philosophy.as_deref(),
            links,
            sections,
        }
    }
}

impl Content<'_> {
    pub fn has_graphic(&self) -> bool {
        match self {
            Self::Projects(rows) | Self::Organizations(rows) => !rows.is_empty(),
            Self::Telemetry(rows) => !rows.is_empty(),
            Self::Technology { mix, .. } => mix.is_some_and(|mix| !mix.rows.is_empty()),
            Self::Calendar(_) => true,
            Self::Research(_) => false,
        }
    }

    pub fn rows(&self) -> Cow<'_, [Row]> {
        match self {
            Self::Projects(rows) | Self::Organizations(rows) | Self::Research(rows) => {
                Cow::Borrowed(rows)
            }
            Self::Telemetry(metrics) => Cow::Owned(
                metrics
                    .iter()
                    .map(|metric| Row {
                        note: metric.state.into(),
                        ..Row::plain(metric.label, &metric.value)
                    })
                    .collect(),
            ),
            Self::Technology { mix, curated } => {
                let mut rows = Vec::new();
                if let Some(mix) = mix {
                    rows.extend(
                        mix.rows
                            .iter()
                            .map(|row| Row::plain(&row.label, percent(row.tenths))),
                    );
                    if mix.omitted_tenths > 0 {
                        rows.push(Row::plain("Omitted share", percent(mix.omitted_tenths)));
                    }
                }
                if !curated.is_empty() {
                    rows.push(Row::plain("Curated technologies", curated.join(" · ")));
                }
                Cow::Owned(rows)
            }
            Self::Calendar(_) => Cow::Borrowed(&[]),
        }
    }

    pub fn empty_text(&self) -> &str {
        match self {
            Self::Organizations(rows) if rows.is_empty() => "No curated organizations available.",
            Self::Research(rows) if rows.is_empty() => "No curated research entries.",
            _ => "",
        }
    }
}

fn section(module: Module, demo: &DemoData) -> Option<Section<'_>> {
    let flags = &demo.config.modules;
    let stats = &demo.stats;
    let section = match module {
        Module::Projects if flags.projects => {
            let rows: Vec<_> = demo
                .displayed()
                .map(|project| {
                    let label = demo
                        .config
                        .projects
                        .featured
                        .iter()
                        .find(|entry| entry.repo.eq_ignore_ascii_case(&project.full_name));
                    let mut meta = Vec::new();
                    if let Some(language) = &project.primary_language {
                        meta.push(language.as_str());
                    }
                    if let Some(role) = project.role {
                        meta.push(role_name(role));
                    }
                    if let Some(lifecycle) = lifecycle_name(project.lifecycle) {
                        meta.push(lifecycle);
                    }
                    Row {
                        title: label
                            .and_then(|entry| entry.label.as_deref())
                            .unwrap_or_else(|| {
                                project
                                    .full_name
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or(&project.full_name)
                            })
                            .into(),
                        detail: label
                            .and_then(|entry| entry.description.as_deref())
                            .or(project.description.as_deref())
                            .unwrap_or("No description available.")
                            .into(),
                        note: meta.join(" · "),
                        href: Some(project.canonical_url.as_url().as_str().into()),
                    }
                })
                .collect();
            Section {
                id: "project-radar",
                title: "Selected engineering projects",
                note: if rows.is_empty() {
                    "No selected repositories.".into()
                } else {
                    format!(
                        "Showing {} of {} selected fixture repositories. Links are synthetic, not verified projects.",
                        rows.len(),
                        stats.selected
                    )
                },
                content: Content::Projects(rows),
            }
        }
        Module::Organizations if flags.organizations => {
            let rows = demo
                .snapshot
                .organizations
                .iter()
                .map(|org| {
                    let count =
                        demo.selected()
                            .iter()
                            .filter(|project| {
                                project.full_name.split_once('/').is_some_and(|(owner, _)| {
                                    owner.eq_ignore_ascii_case(&org.login)
                                })
                            })
                            .count();
                    Row {
                        href: Some(org.canonical_url.as_url().as_str().into()),
                        ..Row::plain(
                            &org.login,
                            format!(
                                "{count} selected {}",
                                if count == 1 { "project" } else { "projects" }
                            ),
                        )
                    }
                })
                .collect();
            Section { id: "organizations", title: "Project ecosystem", note: "Grouped by repository owner. These curated sample organizations do not imply membership or employment.".into(), content: Content::Organizations(rows) }
        }
        Module::Technology if flags.technology => Section {
            id: "technology",
            title: "Technology fingerprint",
            note: language_note(stats.languages.as_ref()),
            content: Content::Technology {
                mix: stats.languages.as_ref(),
                curated: &demo.config.technology.curated,
            },
        },
        Module::Telemetry if flags.telemetry => {
            let mut metrics = Vec::new();
            if demo.config.metrics.include_project_counts {
                metrics.push(Metric {
                    label: "Selected repositories",
                    value: stats.selected.to_string(),
                    state: "",
                });
            }
            if demo.config.organizations.fetch_metadata {
                metrics.push(Metric {
                    label: "Represented organizations",
                    value: stats.represented.to_string(),
                    state: "",
                });
            }
            metrics.extend(metric("Recently pushed", &stats.recently_pushed));
            metrics.extend(metric("Repository stars", &stats.stars));
            Section {
                id: "telemetry",
                title: "Engineering telemetry",
                note: format!(
                    "Across all selected fixture repositories. Repository push dates (last {} UTC days), not personal activity. Star totals are repository-level, not unique stargazers.",
                    demo.config.metrics.window_days
                ),
                content: Content::Telemetry(metrics),
            }
        }
        Module::Contributions => return calendar_section(demo),
        Module::Research if flags.research => {
            let rows = demo
                .config
                .research
                .entries
                .iter()
                .map(|entry| Row {
                    note: research_name(entry.status).into(),
                    href: entry.url.as_deref().and_then(checked_href),
                    ..Row::plain(&entry.title, &entry.summary)
                })
                .collect();
            Section {
                id: "research",
                title: "Research & experiments",
                note: "Curated entries from the synthetic profile, not inferred research.".into(),
                content: Content::Research(rows),
            }
        }
        _ => return None,
    };
    Some(section)
}

fn calendar_section(demo: &DemoData) -> Option<Section<'_>> {
    let calendar = demo.calendar.as_ref()?;
    let known = calendar
        .cells
        .iter()
        .filter(|day| day.count.is_some())
        .count();
    let active = calendar
        .cells
        .iter()
        .filter(|day| day.count.unwrap_or(0) > 0)
        .count();
    Some(Section {
        id: "contributions",
        title: "Synthetic activity calendar",
        note: format!(
            "{} to {} UTC. {active} active days among {known} observed days ({} total days). Missing days are not zero. Synthetic calendar, not GitHub activity.",
            calendar.from,
            calendar.to,
            calendar.cells.len()
        ),
        content: Content::Calendar(calendar),
    })
}

fn language_note(mix: Option<&LanguageMix>) -> String {
    let Some(mix) = mix else {
        return "Measured language composition is disabled.".into();
    };
    let status = if mix.total_bytes == 0 {
        "No language data. "
    } else {
        ""
    };
    format!(
        "{status}Language bytes from {} of {} selected repositories. Whole-repository composition, not authorship or skill.",
        mix.measured, mix.selected
    )
}

pub fn percent(tenths: u16) -> String {
    format!("{}.{:01}%", tenths / 10, tenths % 10)
}

fn metric(label: &'static str, value: &Availability<u64>) -> Option<Metric> {
    let (value, state) = match value {
        Availability::Available { value } => (value.to_string(), ""),
        Availability::Partial { value, .. } => (value.to_string(), "Partial data"),
        Availability::Unavailable { .. } => ("Not available".into(), "Missing data"),
        Availability::Disabled => return None,
    };
    Some(Metric {
        label,
        value,
        state,
    })
}

fn checked_href(url: &str) -> Option<String> {
    HttpsUrl::try_from(url.to_owned()).ok().map(Into::into)
}

fn role_name(role: ProjectRole) -> &'static str {
    match role {
        ProjectRole::Maintainer => "Maintainer",
        ProjectRole::Contributor => "Contributor",
        ProjectRole::Founder => "Founder",
        ProjectRole::Collaborator => "Collaborator",
        ProjectRole::Other => "Other role",
    }
}
fn lifecycle_name(lifecycle: ProjectLifecycle) -> Option<&'static str> {
    Some(match lifecycle {
        ProjectLifecycle::Active => "Active",
        ProjectLifecycle::Maintained => "Maintained",
        ProjectLifecycle::Experiment => "Experiment",
        ProjectLifecycle::Archived => "Archived",
        ProjectLifecycle::Unspecified => return None,
    })
}
fn research_name(status: ResearchStatus) -> &'static str {
    match status {
        ResearchStatus::Exploring => "Exploring",
        ResearchStatus::Building => "Building",
        ResearchStatus::Published => "Published",
        ResearchStatus::Paused => "Paused",
    }
}
