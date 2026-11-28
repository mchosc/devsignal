# ADR 004: Separate engine and consumer repositories

**Status:** Accepted for bootstrap.

Develop the reusable engine in `mchosc/devsignal`. The profile at `mchosc/mchosc` is a separate consumer of a reviewed pin.

Engine development does not modify or publish the profile; personal data and editorial decisions stay in the consumer's approved configuration.
