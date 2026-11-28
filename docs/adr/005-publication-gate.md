# ADR 005: Explicit publication gate

**Status:** Accepted for bootstrap.

Keep collection, offline rendering, validation, and export separate. Make export dry-run by default and require fresh public visibility checks before production apply.

A demo cannot authorize live publication; failed verification blocks publication. The CLI does not push git commits.
