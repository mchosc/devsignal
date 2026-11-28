# Contributing

Keep changes small and link them to a requirement or stage gate. Before requesting review, run the local formatting, Clippy, test, and release-build checks in the [README](README.md#development). Keep tests offline and deterministic. Use only synthetic fixtures for restricted or adversarial input.

Justify new direct dependencies and minimize enabled features. Review the sources, licenses, RustSec advisories, and enabled features of direct and transitive dependencies. Review and include any resulting lockfile changes.

Do not add unsafe code, commit credentials, or publish editorial content without approval. Do not commit raw provider data or use it in fixtures. Keep private selections and GitHub CLI credentials outside Git; put local demo bundles and scratch output in `.devsignal/`. Use placeholders only in `.env.example`. Before committing, check `git diff --cached --name-only`: ignore rules do not protect a file that was already tracked. Record changes to architecture or privacy decisions in an [architecture decision record](docs/adr).
