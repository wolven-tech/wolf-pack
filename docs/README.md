# Docs

| Section | Doc | What it answers |
|---|---|---|
| Concepts | [hub-capabilities.md](concepts/hub-capabilities.md) | every capability a skill hub has, from catalogue and review to routing, client awareness, audience scoping, marketplaces, bundling, usage and gates, with what wolf-pack must do for each |
| Guides | [demo.md](guides/demo.md) | `task demo` and `task demo:codex`: a hub built from nothing, then a Claude Code or Codex session that finds and installs a skill through the router and a second that uses it; what it needs, a recorded run, what it does not show |
| Guides | [repo-rules.md](guides/repo-rules.md) | the repo's git and review rules, and which layer enforces each: merge settings, local git hooks, agent hooks, `.claude/rules`; the repo runs no CI |
| Examples | [../examples/README.md](../examples/README.md) | a fictional git source with one skill per audience, and what `pack scan` lists for each client and audience |
| Plans | [2026-11-30-usage-stream-design.md](plans/2026-11-30-usage-stream-design.md) | usage events and the context-hygiene report: what each client lets us observe, the events, capture hooks, install-id identity, sync, `pack hygiene`, slices by confidence, and the decisions taken |
| Plans | [2026-11-28-allsource-hub-design.md](plans/2026-11-28-allsource-hub-design.md) | the hub on AllSource: event model, projections, Prime routing, source adapters, generated marketplaces, scoping, open questions and slices by confidence |
