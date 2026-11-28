use devsignal_core::config::{Config, ConfigError, Module, PrivacyMode, ProjectLifecycle};
use devsignal_core::domain::valid_login;

const MINIMAL: &str = "schema_version = 1\n[profile]\nusername = 'example'\n";

fn config(extra: &str) -> String {
    format!("{MINIMAL}{extra}\n")
}

fn invalid_field(input: &str, field: &'static str) {
    let error = Config::parse(input).expect_err(field);
    assert!(
        matches!(error, ConfigError::Field { field: actual, .. } if actual == field),
        "expected {field}, got {error:?}"
    );
}

#[test]
fn minimal_config_is_strict_with_reviewable_defaults() {
    let cfg = Config::parse(MINIMAL).unwrap();
    assert_eq!(cfg.profile.username, "example");
    assert_eq!(cfg.profile.locale, "en");
    assert_eq!(cfg.privacy.mode, PrivacyMode::StrictPublic);
    assert!(
        !cfg.privacy.include_public_snapshot
            && !cfg.privacy.include_contact_email
            && !cfg.privacy.allow_custom_theme_paths
    );
    assert_eq!(cfg.metrics.window_days, 365);
    assert!(!cfg.metrics.include_contribution_calendar && !cfg.modules.contributions);
    assert!(cfg.metrics.include_language_bytes && cfg.metrics.include_project_counts);
    assert!(cfg.projects.include.is_empty());
    assert_eq!(
        (cfg.projects.max_selected, cfg.projects.max_displayed),
        (20, 8)
    );
    assert!(
        cfg.projects.exclude_forks
            && cfg.projects.exclude_archived
            && cfg.projects.exclude_profile_repository
    );
    assert_eq!(
        cfg.modules.order,
        [
            Module::Identity,
            Module::Projects,
            Module::Organizations,
            Module::Technology,
            Module::Telemetry,
            Module::Contributions,
            Module::Constellation,
            Module::Timeline,
            Module::Research
        ]
    );
    assert_eq!(cfg.output.profile_template, "profile/README.template.md");
    assert_eq!(cfg.output.managed_assets, "assets/devsignal");
    assert!(cfg.output.readme && cfg.output.svg && cfg.output.json && !cfg.output.website);
    assert_eq!(
        (
            cfg.provider.request_timeout_seconds,
            cfg.provider.max_requests_per_run,
            cfg.provider.max_pages_per_listing,
            cfg.provider.max_retries,
            cfg.provider.max_total_retry_seconds
        ),
        (20, 160, 10, 3, 120)
    );
    assert!(
        cfg.organizations.fetch_metadata
            && cfg.technology.include_other
            && cfg.theme.reduced_motion
    );
    assert_eq!(cfg.technology.max_languages, 8);
}

#[test]
fn unsupported_version_is_distinct_from_bad_toml() {
    let input = MINIMAL.replace("= 1", "= 2");
    assert_eq!(
        Config::parse(&input).unwrap_err(),
        ConfigError::UnsupportedVersion
    );
    for input in [
        "[profile]\nusername = 'example'",
        "schema_version = '1'\n[profile]\nusername = 'example'",
        "schema_version = 1\n[profile]",
    ] {
        assert!(matches!(
            Config::parse(input),
            Err(ConfigError::InvalidToml { .. })
        ));
    }
}

#[test]
fn unknown_nested_keys_report_only_a_safe_line() {
    let error = Config::parse(&config("token = 'DS_TEST_SECRET'")).unwrap_err();
    assert_eq!(error, ConfigError::InvalidToml { line: Some(4) });
    let message = error.to_string();
    assert!(message.contains('4'));
    assert!(!message.contains("token"));
    assert!(!message.contains("DS_TEST_SECRET"));

    for input in [
        "links = [{label = 'work', url = 'https://example.com', token = 'DS_TEST_SECRET'}]",
        "[provider]\ntoken = 'DS_TEST_SECRET'",
        "[provider]\nhost = 'https://example.com'",
        "[projects]\ninclude = ['example/tool']\nfeatured = [{repo = 'example/tool', token = 'DS_TEST_SECRET'}]",
        "[research]\nentries = [{title = 'work', summary = 'test', status = 'building', token = 'DS_TEST_SECRET'}]",
    ] {
        assert!(
            matches!(
                Config::parse(&config(input)),
                Err(ConfigError::InvalidToml { .. })
            ),
            "accepted an unknown field"
        );
    }
}

#[test]
fn valid_multi_org_config_preserves_exclusions_for_deny_precedence() {
    let cfg = Config::parse(&config(
        r#"
bio = "First line\nSecond line"
links = [{label = 'Work', url = 'HTTPS://example.com/elsewhere?q=a@b'}]
[provider]
kind = 'github'
max_retries = 0
[organizations]
include = ['Example-Lab', 'AnotherOrg']
[projects]
selection = 'discover'
include = ['Example/Tool', 'Example/Denied']
exclude = ['example/denied']
[[projects.featured]]
repo = 'example/tool'
role = 'maintainer'
label = 'Tool'
[technology]
curated = ['Rust']
[theme]
name = 'command-centre'
variant = 'dark'
accent = '#0aF10C'
[[research.entries]]
title = 'Experiments'
summary = 'A public summary'
status = 'building'
url = 'https://research.example.com/docs'
"#,
    ))
    .unwrap();
    assert_eq!(cfg.organizations.include, ["Example-Lab", "AnotherOrg"]);
    assert_eq!(cfg.projects.include, ["Example/Tool", "Example/Denied"]);
    assert_eq!(cfg.projects.exclude, ["example/denied"]);
    let featured = &cfg.projects.featured[0];
    assert_eq!(featured.lifecycle, ProjectLifecycle::Unspecified);
    assert_eq!(featured.order, 0);
    assert!(featured.tags.is_empty());
}

#[test]
fn login_and_repo_identifiers_follow_the_same_grammar_in_each_section() {
    assert!(valid_login("A-1"));
    assert!(valid_login(&"a".repeat(39)));
    for login in ["", "-name", "name-", "a--b", "a_b", "é", &"a".repeat(40)] {
        assert!(!valid_login(login));
        invalid_field(&MINIMAL.replace("example", login), "profile.username");
        invalid_field(
            &config(&format!("[organizations]\ninclude = ['{login}']")),
            "organizations.include",
        );
        invalid_field(
            &config(&format!("[projects]\ninclude = ['{login}/tool']")),
            "projects.include",
        );
    }
    for repo in [
        "",
        ".",
        "..",
        "bad/name",
        "space name",
        "é",
        &"a".repeat(101),
    ] {
        invalid_field(
            &config(&format!("[projects]\nexclude = ['example/{repo}']")),
            "projects.exclude",
        );
    }
    let repo = format!(".foo_1-{}", "a".repeat(93));
    Config::parse(&config(&format!(
        "[projects]\ninclude = ['example/{repo}']"
    )))
    .unwrap();
}

#[test]
fn duplicates_and_featured_conflicts_are_case_insensitive() {
    for (input, field) in [
        (
            "[organizations]\ninclude = ['Example', 'example']",
            "organizations.include",
        ),
        (
            "[projects]\ninclude = ['Example/tool', 'example/TOOL']",
            "projects.include",
        ),
        (
            "[projects]\nexclude = ['Example/tool', 'example/TOOL']",
            "projects.exclude",
        ),
        (
            "[projects]\nmax_selected = 1\nmax_displayed = 1\ninclude = ['example/a','example/b']",
            "projects.include",
        ),
        (
            "[projects]\nfeatured = [{repo = 'example/tool'}]",
            "projects.featured",
        ),
        (
            "[projects]\ninclude = ['example/tool']\nexclude = ['Example/Tool']\nfeatured = [{repo = 'example/tool'}]",
            "projects.featured",
        ),
        (
            "[projects]\ninclude = ['example/tool']\nfeatured = [{repo = 'example/tool'}, {repo = 'EXAMPLE/TOOL'}]",
            "projects.featured",
        ),
    ] {
        invalid_field(&config(input), field);
    }
}

#[test]
fn feature_lifecycles_and_roles_use_only_known_labels() {
    for (name, expected) in [
        ("active", ProjectLifecycle::Active),
        ("maintained", ProjectLifecycle::Maintained),
        ("experiment", ProjectLifecycle::Experiment),
        ("archived", ProjectLifecycle::Archived),
        ("unspecified", ProjectLifecycle::Unspecified),
    ] {
        let input = config(&format!(
            "[projects]\ninclude = ['example/tool']\nfeatured = [{{repo = 'example/tool', lifecycle = '{name}'}}]"
        ));
        assert_eq!(
            Config::parse(&input).unwrap().projects.featured[0].lifecycle,
            expected
        );
    }
    for role in [
        "maintainer",
        "contributor",
        "founder",
        "collaborator",
        "other",
    ] {
        let input = config(&format!(
            "[projects]\ninclude = ['example/tool']\nfeatured = [{{repo = 'example/tool', role = '{role}'}}]"
        ));
        Config::parse(&input).unwrap();
    }
    for input in [
        "[projects]\ninclude = ['example/tool']\nfeatured = [{repo = 'example/tool', lifecycle = 'experimental'}]",
        "[projects]\ninclude = ['example/tool']\nfeatured = [{repo = 'example/tool', role = 'unknown'}]",
        "[projects]\nselection = 'automatic'",
        "[provider]\nkind = 'other'",
        "[privacy]\nmode = 'private'",
        "[theme]\nvariant = 'auto'",
        "[theme]\nname = 'custom'",
        "[research]\nentries = [{title = 't', summary = 's', status = 'active'}]",
    ] {
        assert!(
            matches!(
                Config::parse(&config(input)),
                Err(ConfigError::InvalidToml { .. })
            ),
            "accepted an invalid enum label"
        );
    }
}

#[test]
fn numeric_limits_are_enforced() {
    for (table, key, low, high) in [
        ("provider", "request_timeout_seconds", 0, 61),
        ("provider", "max_requests_per_run", 0, 1001),
        ("provider", "max_pages_per_listing", 0, 101),
        ("provider", "max_total_retry_seconds", 0, 301),
        ("projects", "max_selected", 0, 101),
        ("projects", "max_displayed", 0, 21),
        ("technology", "max_languages", 0, 21),
        ("metrics", "window_days", 0, 366),
    ] {
        for value in [low, high] {
            let input = config(&format!("[{table}]\n{key} = {value}"));
            assert!(
                matches!(Config::parse(&input), Err(ConfigError::Field { field, .. }) if field == format!("{table}.{key}"))
            );
        }
    }
    invalid_field(
        &config("[provider]\nmax_retries = 6"),
        "provider.max_retries",
    );
}

#[test]
fn profile_text_is_bounded_by_unicode_characters() {
    for (key, expected_field, max) in [
        ("display_name", "profile.display_name", 80),
        ("headline", "profile.headline", 160),
        ("bio", "profile.bio", 600),
        ("philosophy", "profile.philosophy", 300),
        ("locale", "profile.locale", 32),
    ] {
        Config::parse(&config(&format!("{key} = '{}'", "é".repeat(max)))).unwrap();
        invalid_field(
            &config(&format!("{key} = '{}'", "é".repeat(max + 1))),
            expected_field,
        );
    }
    for (input, field) in [
        (r#"display_name = "a\u0001b""#, "profile.display_name"),
        (r#"headline = "a\nb""#, "profile.headline"),
        (r#"bio = "a\tb""#, "profile.bio"),
        ("locale = ''", "profile.locale"),
        (
            "links = [{label = ' ', url = 'https://example.com'}]",
            "profile.links",
        ),
        ("[technology]\ncurated = ['']", "technology.curated"),
        (
            "[research]\nentries = [{title = '', summary = 's', status = 'paused'}]",
            "research.entries",
        ),
        (
            "[research]\nentries = [{title = 't', summary = '', status = 'published'}]",
            "research.entries",
        ),
    ] {
        invalid_field(&config(input), field);
    }
}

#[test]
fn list_and_nested_text_limits_are_enforced() {
    for (input, field) in [
        (
            format!(
                "links = [{}]",
                ["{label = 'l', url = 'https://example.com'}"; 11].join(",")
            ),
            "profile.links",
        ),
        (
            format!(
                "links = [{{label = '{}', url = 'https://example.com'}}]",
                "x".repeat(81)
            ),
            "profile.links",
        ),
        (
            format!(
                "links = [{{label = 'l', url = 'https://example.com/{}'}}]",
                "x".repeat(2048)
            ),
            "profile.links",
        ),
        (
            format!(
                "[organizations]\ninclude = [{}]",
                (0..21)
                    .map(|i| format!("'org-{i}'"))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            "organizations.include",
        ),
        (
            format!(
                "[projects]\nexclude = [{}]",
                (0..101)
                    .map(|i| format!("'example/tool-{i}'"))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            "projects.exclude",
        ),
        (
            format!("[technology]\ncurated = [{}]", ["'Rust'"; 33].join(",")),
            "technology.curated",
        ),
        (
            format!("[technology]\ncurated = ['{}']", "x".repeat(81)),
            "technology.curated",
        ),
        (
            format!(
                "[research]\nentries = [{}]",
                ["{title = 't', summary = 's', status = 'exploring'}"; 13].join(",")
            ),
            "research.entries",
        ),
        (
            format!(
                "[research]\nentries = [{{title = '{}', summary = 's', status = 'building'}}]",
                "x".repeat(101)
            ),
            "research.entries",
        ),
        (
            format!(
                "[research]\nentries = [{{title = 't', summary = '{}', status = 'paused'}}]",
                "x".repeat(301)
            ),
            "research.entries",
        ),
    ] {
        invalid_field(&config(&input), field);
    }
    for field in [
        format!("label = '{}'", "x".repeat(81)),
        format!("description = '{}'", "x".repeat(301)),
        format!("tags = [{}]", ["'x'"; 13].join(",")),
        format!("tags = ['{}']", "x".repeat(41)),
    ] {
        invalid_field(
            &config(&format!(
                "[projects]\ninclude = ['example/tool']\nfeatured = [{{repo = 'example/tool', {field}}}]"
            )),
            "projects.featured",
        );
    }
}

#[test]
fn links_allow_only_well_formed_public_https_display_urls() {
    for url in [
        "http://example.com",
        "https://exa mple.com",
        "https://one",
        "https://localhost.",
        "https://example.com/#",
        "https://host.localhost./",
        "https://host.LOCAL",
        "https://host.internal",
        "https://host.test",
        "https://host.invalid",
        "https://user:pw@example.com",
        "https://@example.com/",
        "https://127.0.0.1/",
        "https://0x7f000001/",
        "https://[::1]/",
        "https://8.8.8.8/",
        "https:///example.com",
        "https:example.com",
        "https://example..com",
        "https://example.com:65536",
        "https://example.com\\path",
        "",
    ] {
        let input = config(&format!("links = [{{label = 'site', url = '{url}'}}]"));
        invalid_field(&input, "profile.links");
    }
    invalid_field(
        &config(r#"links = [{label = 'site', url = "https://example.com/\n"}]"#),
        "profile.links",
    );
    invalid_field(
        &config(
            "[research]\nentries = [{title = 't', summary = 's', status = 'exploring', url = 'https://host.internal'}]",
        ),
        "research.entries",
    );
    Config::parse(&config(
        "links = [{label = 'site', url = 'https://www.example.com.:8443/docs?q=a@b'}]",
    ))
    .unwrap();
}

#[test]
fn calendar_requires_aggregate_mode_and_the_contributions_module_before_module_order() {
    let strict = config(
        "[metrics]\ninclude_contribution_calendar = true\n[modules]\ncontributions = true\norder = []",
    );
    invalid_field(&strict, "metrics.include_contribution_calendar");
    let aggregate = "[privacy]\nmode = 'public_profile_aggregate'\n[metrics]\ninclude_contribution_calendar = true";
    invalid_field(&config(aggregate), "metrics.include_contribution_calendar");
    let both = Config::parse(&config(&format!(
        "{aggregate}\n[modules]\ncontributions = true"
    )))
    .unwrap();
    assert!(both.metrics.include_contribution_calendar && both.modules.contributions);
    invalid_field(
        &config("[privacy]\nallow_custom_theme_paths = true"),
        "privacy.allow_custom_theme_paths",
    );
}

#[test]
fn contributions_module_requires_calendar_collection() {
    let input = config(
        "[privacy]\nmode = 'public_profile_aggregate'\n[metrics]\ninclude_contribution_calendar = false\n[modules]\ncontributions = true",
    );
    invalid_field(&input, "metrics.include_contribution_calendar");
}

#[test]
fn unique_module_order_covers_all_enabled_modules_and_timeline_requires_releases() {
    invalid_field(&config("[modules]\norder = ['identity']"), "modules.order");
    invalid_field(
        &config(
            "[modules]\norder = ['identity','projects','organizations','technology','telemetry','research','research']",
        ),
        "modules.order",
    );
    let unknown = Config::parse(&config("[modules]\norder = ['identity','bogus']"));
    assert!(matches!(unknown, Err(ConfigError::InvalidToml { .. })));
    for input in [
        "[metrics]\ninclude_releases = true",
        "[modules]\ntimeline = true",
    ] {
        invalid_field(&config(input), "metrics.include_releases");
    }
    Config::parse(&config("[metrics]\ninclude_releases = true\n[modules]\ntimeline = true\ntelemetry = false\norder = ['timeline','identity','projects','organizations','technology']")).unwrap();
}

#[test]
fn only_strict_rgb_accents_are_accepted() {
    for accent in ["#fff", "123456", "#00000g", "#12345678", " #123456"] {
        invalid_field(
            &config(&format!("[theme]\naccent = '{accent}'")),
            "theme.accent",
        );
    }
}

#[test]
fn repository_relative_paths_are_safe_and_use_component_aware_overlap_checks() {
    for path in [
        "",
        "/absolute",
        "a/",
        "a//b",
        ".",
        "a/../b",
        "a/./b",
        "a\\b",
        "C:drive",
        " a/b",
        "a/b ",
        "a/ b",
        ".GiT/file",
        "a/.DevSignal/b",
        "README.md",
    ] {
        invalid_field(
            &config(&format!("[output]\nmanaged_assets = '{path}'")),
            "output.managed_assets",
        );
    }
    invalid_field(
        &config(
            r#"[output]
profile_template = "a\u0000b""#,
        ),
        "output.profile_template",
    );
    invalid_field(
        &config("[output]\nprofile_template = 'rEaDmE.Md/nested'"),
        "output.profile_template",
    );
    for (template, assets) in [
        ("output", "OUTPUT"),
        ("output/template", "OUTPUT"),
        ("output", "OUTPUT/assets"),
    ] {
        invalid_field(
            &config(&format!(
                "[output]\nprofile_template = '{template}'\nmanaged_assets = '{assets}'"
            )),
            "output.managed_assets",
        );
    }
    Config::parse(&config("[output]\nprofile_template = 'assets/profile.md'\nmanaged_assets = 'assets/profile.md-other' ")).unwrap();
}

#[test]
fn unicode_output_paths_reject_case_aliases() {
    invalid_field(
        &config("[output]\nprofile_template = 'café/template.md'\nmanaged_assets = 'CAFÉ'"),
        "output.managed_assets",
    );
    invalid_field(
        &config("[output]\nprofile_template = 'Straße'\nmanaged_assets = 'STRASSE/assets'"),
        "output.managed_assets",
    );
}

#[test]
fn unicode_output_paths_distinguish_siblings_under_normalization_aliases() {
    invalid_field(
        &config("[output]\nprofile_template = 'café'\nmanaged_assets = 'CAFE\u{301}/images'"),
        "output.managed_assets",
    );
    Config::parse(&config(
        "[output]\nprofile_template = 'café/template.md'\nmanaged_assets = 'CAFE\u{301}/assets'",
    ))
    .unwrap();
}

#[test]
fn unicode_output_paths_reject_aliases_of_protected_segments() {
    invalid_field(
        &config("[output]\nmanaged_assets = 'assets/.devſignal/out'"),
        "output.managed_assets",
    );
}

#[test]
fn output_paths_reject_default_ignorable_code_points_but_accept_ordinary_unicode() {
    Config::parse(&config(
        "[output]\nprofile_template = '资料/café.md'\nmanaged_assets = 'résumé/assets'",
    ))
    .unwrap();
    for path in [
        "assets/.gi\u{200b}t/out",
        "assets\u{fe0f}",
        "assets\u{e0100}",
    ] {
        invalid_field(
            &config(&format!("[output]\nmanaged_assets = '{path}'")),
            "output.managed_assets",
        );
    }
    invalid_field(
        &config("[output]\nprofile_template = 'README.md\u{034f}'"),
        "output.profile_template",
    );
}

#[test]
fn field_errors_do_not_report_input_values() {
    let error =
        Config::parse(&config("[output]\nmanaged_assets = '../DS_TEST_SECRET'")).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("output.managed_assets"));
    assert!(!message.contains("DS_TEST_SECRET"));
}
