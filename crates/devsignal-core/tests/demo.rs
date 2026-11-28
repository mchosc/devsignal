use devsignal_core::{
    demo::{DemoCalendar, DemoCase, DemoError, load_demo, prepare_fixture},
    metrics::language_mix,
    snapshot::{Availability, Snapshot},
};
use serde_json::{Value, json};

const CONFIG: &str = "schema_version = 1\n[profile]\nusername = 'example'\n[projects]\ninclude = ['example/a', 'example/b', 'example/c', 'example/d', 'example/forked', 'example/archived', 'example/example']\nexclude = ['example/d']\nmax_displayed = 2\n[[projects.featured]]\nrepo = 'example/b'\nlabel = 'Featured'\n[metrics]\nwindow_days = 30";

fn project(name: &str, push: Option<&str>, stars: Option<u64>, languages: Option<Value>) -> Value {
    json!({"id":format!("fixture:{name}"), "full_name":format!("example/{name}"),
        "canonical_url": format!("https://github.com/example/{name}"), "visibility":"public_fixture",
        "lifecycle":"unspecified", "stars":stars, "language_bytes":languages, "pushed_at":push,
        "archived":name=="archived", "is_fork":name=="forked"})
}

fn wire(projects: &[Value]) -> String {
    json!({"schema_version":1,"provider":"fixture","as_of":"2026-11-01T00:00:00Z",
        "subject":{"username":"example","display_name":"Synthetic Example"},
        "scope":{"privacy_mode":"strict_public","selection":"explicit","demo":true},
        "projects":projects,"organizations":[],
        "metrics":{"selected_repositories":{"status":"disabled"}},
        "quality":{"complete":true,"warnings":[]}})
    .to_string()
}

#[test]
fn rich_demo_keeps_metrics_scope_larger_than_the_display() {
    let demo = load_demo(DemoCase::Rich).unwrap();
    assert!(demo.snapshot.scope.demo);
    assert_eq!(demo.selected().len(), 12);
    assert_eq!(demo.displayed().count(), 8);
    assert_eq!(demo.snapshot.organizations.len(), 3);
    assert!(demo.calendar.is_some());
    assert!(!demo.config.metrics.include_contribution_calendar);
}

#[test]
fn filtering_precedes_counts_and_order_is_independent_of_input_order() {
    let a = project("a", Some("2026-11-01T00:00:00Z"), Some(0), None);
    let mut rows = vec![
        a.clone(),
        project("b", Some("2026-10-02T00:00:00Z"), None, Some(json!({}))),
        project("c", Some("2026-11-02T00:00:00Z"), Some(5), None),
        project("d", None, Some(100), None),
        project("forked", None, Some(100), None),
        project("archived", None, Some(100), None),
        project("example", None, Some(100), None),
        a,
    ];
    let prepared = prepare_fixture(CONFIG, &wire(&rows), None).unwrap();
    let names: Vec<_> = prepared
        .selected()
        .iter()
        .map(|p| p.full_name.as_str())
        .collect();
    assert_eq!(names, ["example/b", "example/c", "example/a"]);
    assert_eq!(prepared.displayed().count(), 2);
    assert!(matches!(
        prepared.stats.recently_pushed,
        Availability::Available { value: 2 }
    ));
    assert!(matches!(
        prepared.stats.stars,
        Availability::Partial { value: 5, .. }
    ));
    assert_eq!(
        serde_json::to_value(&prepared.snapshot.metrics.selected_repositories).unwrap()["value"],
        3
    );
    rows.reverse();
    let reordered = prepare_fixture(CONFIG, &wire(&rows), None).unwrap();
    assert_eq!(
        serde_json::to_vec(&prepared.snapshot).unwrap(),
        serde_json::to_vec(&reordered.snapshot).unwrap()
    );
}

#[test]
fn conflicting_duplicate_ids_and_names_fail_instead_of_inflating_counts() {
    let a = project("a", None, Some(1), None);
    let mut b = project("b", None, Some(2), None);
    b["id"] = a["id"].clone();
    assert!(matches!(
        prepare_fixture(CONFIG, &wire(&[a.clone(), b]), None),
        Err(DemoError::ConflictingIdentity)
    ));
    let mut alias = a.clone();
    alias["id"] = json!("fixture:alias");
    alias["full_name"] = json!("example/A");
    assert!(matches!(
        prepare_fixture(CONFIG, &wire(&[a, alias]), None),
        Err(DemoError::ConflictingIdentity)
    ));
}

#[test]
fn language_rounding_keeps_ties_and_omitted_share_on_the_original_denominator() {
    let input = wire(&[
        project("a", None, None, Some(json!({"Rust":600,"TypeScript":400}))),
        project("b", None, None, Some(json!({"Rust":200,"Python":800}))),
        project("c", None, None, None),
    ]);
    let snapshot = Snapshot::parse_json(&input).unwrap();
    let mix = language_mix(&snapshot.projects, 3, true).unwrap();
    let rows: Vec<_> = mix
        .rows
        .iter()
        .map(|row| (row.label.as_str(), row.tenths))
        .collect();
    assert_eq!(rows, [("Python", 400), ("Rust", 400), ("TypeScript", 200)]);
    assert_eq!((mix.measured, mix.selected, mix.total_bytes), (2, 3, 2000));
    let short = language_mix(&snapshot.projects, 1, false).unwrap();
    assert_eq!((short.rows[0].tenths, short.omitted_tenths), (400, 600));
    let other = language_mix(&snapshot.projects, 1, true).unwrap();
    assert_eq!(other.rows[1].tenths, 600);
}

#[test]
fn no_project_measurement_is_not_a_zero_measurement() {
    let rows = [project("a", None, None, Some(json!({})))];
    let prepared = prepare_fixture(CONFIG, &wire(&rows), None).unwrap();
    assert!(matches!(
        prepared.stats.stars,
        Availability::Unavailable { .. }
    ));
    let mix = prepared.stats.languages.unwrap();
    assert_eq!((mix.measured, mix.selected, mix.total_bytes), (1, 1, 0));
    assert!(mix.rows.is_empty());
    let minimal = load_demo(DemoCase::Minimal).unwrap();
    assert!(minimal.selected().is_empty());
    assert!(minimal.calendar.is_none());
    assert!(
        !load_demo(DemoCase::Adversarial)
            .unwrap()
            .selected()
            .is_empty()
    );
}

#[test]
fn calendar_preserves_leap_day_missing_and_explicit_zero() {
    let days = r#"{"from":"2024-02-28","to":"2024-03-03","days":[{"date":"2024-02-29","count":0},{"date":"2024-03-03","count":7}]}"#;
    let calendar = DemoCalendar::parse_json(days).unwrap();
    assert_eq!(
        calendar
            .cells
            .iter()
            .map(|cell| (cell.week, cell.weekday, cell.count))
            .collect::<Vec<_>>(),
        [
            (0, 3, None),
            (0, 4, Some(0)),
            (0, 5, None),
            (0, 6, None),
            (1, 0, Some(7))
        ]
    );
    let duplicate = days.replace("2024-03-03\",\"count\":7", "2024-02-29\",\"count\":7");
    assert!(DemoCalendar::parse_json(&duplicate).is_err());
    let outside = days.replace("2024-02-29", "2024-02-27");
    assert!(DemoCalendar::parse_json(&outside).is_err());
    assert!(DemoCalendar::parse_json(&days.replace("2024-02-28", "2023-02-28")).is_err());
}
