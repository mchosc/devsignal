# Offline demo metrics

These metrics describe the bundled demo only. For authored additions and deletions by language, see the separate [activity preview](activity.md).

The Command Centre demo uses fixed synthetic data with a UTC reference instant. The figures do not describe a real developer, organization, or repository. Metrics cover all selected fixture repositories after inclusion, exclusion, fork/archive/self-profile filtering, and deduplication. The project radar displays only the highest-ranked entries, capped separately.

| Metric | Meaning |
| --- | --- |
| Selected repositories | Distinct, approved fixture repositories after filtering. It is not a total owned by the subject. |
| Represented organizations | Curated fixture organizations with fixture metadata, not employers or memberships. Projects are grouped by repository owner. |
| Recently pushed | Selected repositories with a repository push date in the inclusive UTC interval ending at the fixture reference instant. This is repository activity, not the subject's commits. |
| Repository stars | Sum of available star counts for selected repositories, not unique stargazers or an assessment of engineering skill. |
| Language composition | Bytes across the complete contents of selected repositories with language measurements, not authorship, effort, or skill. Curated technologies appear separately. |
| Synthetic activity calendar | Dated fixture buckets with count thresholds of 0, 1–2, 3–5, and 6+. Missing buckets are not zero. No GitHub contribution data is fetched. |

Values measured as zero display as zero. When some repository counts or dates are missing, the observed total is flagged as partial; when all are missing for a nonempty selection, the metric is unavailable. Disabled metrics are omitted. Language coverage shows the number of repositories that supplied a measurement, including an explicit empty map. A zero total yields “No language data,” not an invented distribution.

Language byte counts are sorted by descending aggregate bytes, then by label. The top configured entries and the remaining combined share are rounded to tenths of a percent by largest remainder. If the remaining group is hidden, the visible values are not renormalized; the omitted share is reported.
