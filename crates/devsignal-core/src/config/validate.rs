use super::{Config, ConfigError, Module, Output, PrivacyMode, Profile, Projects};
use crate::domain::{parse_https_url, valid_login, valid_repo_name};
use caseless::canonical_caseless_match_str;
use icu_properties::{CodePointSetData, props::DefaultIgnorableCodePoint};
use std::collections::HashSet;

pub(super) fn validate(config: &Config) -> Result<(), ConfigError> {
    profile(&config.profile)?;
    let provider = &config.provider;
    for (field, value, range) in [
        (
            "provider.request_timeout_seconds",
            provider.request_timeout_seconds,
            1..=60,
        ),
        (
            "provider.max_requests_per_run",
            provider.max_requests_per_run,
            1..=1000,
        ),
        (
            "provider.max_pages_per_listing",
            provider.max_pages_per_listing,
            1..=100,
        ),
        ("provider.max_retries", provider.max_retries, 0..=5),
        (
            "provider.max_total_retry_seconds",
            provider.max_total_retry_seconds,
            1..=300,
        ),
        (
            "technology.max_languages",
            config.technology.max_languages,
            1..=20,
        ),
        ("metrics.window_days", config.metrics.window_days, 1..=365),
    ] {
        require(range.contains(&value), field, "outside the allowed range")?;
    }
    require(
        config.organizations.include.len() <= 20,
        "organizations.include",
        "at most 20 organizations are allowed",
    )?;
    unique_ids(
        &config.organizations.include,
        valid_login,
        "organizations.include",
    )?;
    projects(&config.projects)?;
    require(
        bounded_list(&config.technology.curated, 32, 80),
        "technology.curated",
        "expected at most 32 nonempty items of up to 80 characters without controls",
    )?;
    modules(config)?;
    require(
        config.theme.accent.as_ref().is_none_or(|accent| {
            accent
                .strip_prefix('#')
                .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        }),
        "theme.accent",
        "expected a color in #RRGGBB format",
    )?;
    require(
        config.research.entries.len() <= 12,
        "research.entries",
        "at most 12 entries are allowed",
    )?;
    for entry in &config.research.entries {
        require(
            valid_text(&entry.title, 100, true, false)
                && valid_text(&entry.summary, 300, true, false),
            "research.entries",
            "expected nonempty title and summary of up to 100 and 300 characters without controls",
        )?;
        require(
            entry.url.as_deref().is_none_or(valid_link),
            "research.entries",
            "expected a public HTTPS display URL of up to 2048 characters",
        )?;
    }
    output(&config.output)
}

fn profile(profile: &Profile) -> Result<(), ConfigError> {
    require(
        valid_login(&profile.username),
        "profile.username",
        "expected 1–39 ASCII letters or digits with only single internal hyphens",
    )?;
    for (value, max, field, line_breaks) in [
        (
            profile.display_name.as_deref(),
            80,
            "profile.display_name",
            false,
        ),
        (profile.headline.as_deref(), 160, "profile.headline", false),
        (profile.bio.as_deref(), 600, "profile.bio", true),
        (
            profile.philosophy.as_deref(),
            300,
            "profile.philosophy",
            true,
        ),
    ] {
        require(
            value.is_none_or(|text| valid_text(text, max, false, line_breaks)),
            field,
            "text is too long or contains disallowed control characters",
        )?;
    }
    require(
        valid_text(&profile.locale, 32, true, false),
        "profile.locale",
        "expected a nonempty locale of up to 32 characters without controls",
    )?;
    require(
        profile.links.len() <= 10,
        "profile.links",
        "at most 10 links are allowed",
    )?;
    for link in &profile.links {
        require(
            valid_text(&link.label, 80, true, false),
            "profile.links",
            "expected a nonempty label of up to 80 characters without controls",
        )?;
        require(
            valid_link(&link.url),
            "profile.links",
            "expected a public HTTPS display URL of up to 2048 characters",
        )?;
    }
    Ok(())
}

fn projects(projects: &Projects) -> Result<(), ConfigError> {
    require(
        (1..=100).contains(&projects.max_selected),
        "projects.max_selected",
        "expected a value from 1 to 100",
    )?;
    require(
        (1..=projects.max_selected).contains(&projects.max_displayed),
        "projects.max_displayed",
        "expected a value from 1 to max_selected",
    )?;
    require(
        projects.include.len() <= projects.max_selected as usize,
        "projects.include",
        "may not contain more than max_selected repositories",
    )?;
    require(
        projects.exclude.len() <= 100,
        "projects.exclude",
        "at most 100 excluded repositories are allowed",
    )?;
    let include = unique_ids(&projects.include, valid_full_name, "projects.include")?;
    let exclude = unique_ids(&projects.exclude, valid_full_name, "projects.exclude")?;
    let mut featured = HashSet::new();
    for entry in &projects.featured {
        let repo = entry.repo.to_ascii_lowercase();
        require(
            include.contains(&repo) && !exclude.contains(&repo),
            "projects.featured",
            "each featured repository must be included and not excluded",
        )?;
        require(
            featured.insert(repo),
            "projects.featured",
            "duplicate repository (case-insensitive)",
        )?;
        require(
            entry
                .label
                .as_deref()
                .is_none_or(|s| valid_text(s, 80, false, false)),
            "projects.featured",
            "label is limited to 80 characters without controls",
        )?;
        require(
            entry
                .description
                .as_deref()
                .is_none_or(|s| valid_text(s, 300, false, false)),
            "projects.featured",
            "description is limited to 300 characters without controls",
        )?;
        require(
            bounded_list(&entry.tags, 12, 40),
            "projects.featured",
            "expected at most 12 nonempty tags of up to 40 characters without controls",
        )?;
    }
    Ok(())
}

fn modules(config: &Config) -> Result<(), ConfigError> {
    let modules = &config.modules;
    require(
        !config.privacy.allow_custom_theme_paths,
        "privacy.allow_custom_theme_paths",
        "only bundled themes are supported",
    )?;
    let calendar = config.metrics.include_contribution_calendar;
    require(
        calendar == modules.contributions,
        "metrics.include_contribution_calendar",
        "must match the contributions module setting",
    )?;
    require(
        !calendar || config.privacy.mode == PrivacyMode::PublicProfileAggregate,
        "metrics.include_contribution_calendar",
        "requires public_profile_aggregate",
    )?;
    require(
        config.metrics.include_releases == modules.timeline,
        "metrics.include_releases",
        "must match the timeline module setting",
    )?;
    let order: HashSet<_> = modules.order.iter().copied().collect();
    require(
        order.len() == modules.order.len(),
        "modules.order",
        "modules may not repeat",
    )?;
    for (module, enabled) in [
        (Module::Identity, modules.identity),
        (Module::Projects, modules.projects),
        (Module::Organizations, modules.organizations),
        (Module::Technology, modules.technology),
        (Module::Telemetry, modules.telemetry),
        (Module::Contributions, modules.contributions),
        (Module::Constellation, modules.constellation),
        (Module::Timeline, modules.timeline),
        (Module::Research, modules.research),
    ] {
        require(
            !enabled || order.contains(&module),
            "modules.order",
            "must contain each enabled module",
        )?;
    }
    Ok(())
}

fn output(output: &Output) -> Result<(), ConfigError> {
    let template = &output.profile_template;
    let assets = &output.managed_assets;
    for (field, path) in [
        ("output.profile_template", template),
        ("output.managed_assets", assets),
    ] {
        require(
            safe_output_path(path),
            field,
            "expected a clean relative path outside .git and .devsignal",
        )?;
        require(
            !output_paths_overlap(path, "README.md"),
            field,
            "may not overlap README.md",
        )?;
    }
    require(
        !output_paths_overlap(template, assets),
        "output.managed_assets",
        "may not overlap the profile template",
    )
}

/// Checks lexical repository-relative path safety without following symlinks.
pub fn safe_output_path(path: &str) -> bool {
    // Some filesystems ignore these code points during lookup.
    let ignorable = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    !path.contains(['\\', ':'])
        && !path
            .chars()
            .any(|ch| ch.is_control() || ignorable.contains(ch))
        && path.split('/').all(|part| {
            !matches!(part, "" | "." | "..")
                && part.trim() == part
                && !canonical_caseless_match_str(part, ".git")
                && !canonical_caseless_match_str(part, ".devsignal")
        })
}

/// Checks equality or ancestry between two lexically safe paths by Unicode caseless comparison.
/// This does not check symlinks or other filesystem aliases.
pub fn output_paths_overlap(a: &str, b: &str) -> bool {
    a.split('/')
        .zip(b.split('/'))
        .all(|(a, b)| canonical_caseless_match_str(a, b))
}

fn unique_ids(
    values: &[String],
    valid: fn(&str) -> bool,
    field: &'static str,
) -> Result<HashSet<String>, ConfigError> {
    let mut seen = HashSet::new();
    for value in values {
        require(valid(value), field, "invalid identifier")?;
        require(
            seen.insert(value.to_ascii_lowercase()),
            field,
            "duplicate identifier (case-insensitive)",
        )?;
    }
    Ok(seen)
}

fn valid_full_name(name: &str) -> bool {
    name.split_once('/')
        .is_some_and(|(owner, repo)| valid_login(owner) && valid_repo_name(repo))
}

fn valid_link(value: &str) -> bool {
    value.chars().count() <= 2048 && parse_https_url(value).is_some()
}

fn bounded_list(values: &[String], max_items: usize, max_chars: usize) -> bool {
    values.len() <= max_items
        && values
            .iter()
            .all(|value| valid_text(value, max_chars, true, false))
}

fn valid_text(value: &str, max: usize, required: bool, line_breaks: bool) -> bool {
    (!required || !value.trim().is_empty())
        && value.chars().count() <= max
        && !value
            .chars()
            .any(|ch| ch.is_control() && !(line_breaks && ch == '\n'))
}

fn require(condition: bool, field: &'static str, rule: &'static str) -> Result<(), ConfigError> {
    if condition {
        Ok(())
    } else {
        Err(ConfigError::Field { field, rule })
    }
}
