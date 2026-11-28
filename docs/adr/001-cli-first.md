# ADR 001: Rust CLI-first modular monolith

**Status:** Accepted for bootstrap.

Use one Rust CLI process with separate core, provider, rendering, and composition boundaries.

Core stays independent of GitHub and rendering. Introduce no plugin runtime or service boundary for P0.
