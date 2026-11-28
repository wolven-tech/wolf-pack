# wolf-pack

A skill hub on AllSource: catalogue, routing, scoping and marketplaces for Claude and Codex, for
any source of skills. Read `docs/concepts/hub-capabilities.md` before changing behaviour; every
capability there is a requirement. Index: `docs/README.md`.

| Path | What |
|---|---|
| `crates/wolf-pack/` | the `pack` CLI; domain, sources and marketplace code land here first and split into crates when a second consumer appears |
| `docs/concepts/` | what the hub does and why |
| `docs/plans/` | designs; one per decision-sized change |

## Commands

```bash
task check   # cargo fmt --check, clippy -D warnings, tests
```

## Rules

- Rust for all code. No Python or Node unless a library forces it.
- Fixtures stay fictional: no company names, catalogue ids, page ids or internal URLs from any
  real hub.
- No secrets in any file.
- Feature branch and PR, never a push to `main`; one commit per PR.
- Track work in chronis (`cn ... --toon`).
- Generated files (marketplaces, plugin manifests, bundles) are never edited by hand; change the
  generator or the catalogue.
- Every check runs in CI as its own step. A check that only runs inside a local "all" target runs
  nowhere.
- Deliverables are files under `docs/`, Markdown by default, each indexed in `docs/README.md`.
