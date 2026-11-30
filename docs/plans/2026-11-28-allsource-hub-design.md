# Design: a skill hub on AllSource

Status: proposed. Capabilities it must keep: [hub-capabilities.md](../concepts/hub-capabilities.md).

## Goal

Point wolf-pack at any source of skills and get a working hub: a catalogue people can browse and
curate, a router agents use to find and load the right entry, and marketplaces that install
entries into Claude and Codex, scoped to who should see them. The catalogue lives in AllSource,
not in a document tool.

## Why AllSource, not Notion

The first hub kept its catalogue in Notion and copied it one way into AllSource Prime for routing.
That gave a good curation UI and three recurring costs: a sync that must never delete on a partial
read, a write path that needs curator rights in a third-party tool, and history that lives in page
versions rather than in data. AllSource Core is an event store with projections and time-travel
queries, and Prime is already the routing graph, so the catalogue can be the event log itself:

- **History is the data.** Submission, review, grade, release, deprecation and usage are events on
  an entry's stream. "What did this entry look like when we accepted it" is a time-travel query.
- **No sync.** The catalogue projection and Prime's nodes derive from the same events.
- **Provenance by construction.** Every event names its actor and source.

What Notion gave that AllSource must replace: a browsable, commentable page per entry. See open
question 1.

## Architecture

```
sources ──► adapters ──► catalogue events (AllSource Core) ──► projections
 git repo                 entry.submitted                       catalogue (current state)
 marketplaces             entry.reviewed / commented            per-client marketplaces
 Agent Skills dirs        entry.graded                          Prime nodes + vectors
 archive URL              release.published                     usage counts
 Notion (import once)     entry.deprecated
                          skill.used
                                 │
                 ┌───────────────┼──────────────────┐
              router skill   marketplace build   browse UI
              (Prime recall) (Claude + Codex)    (open question 1)
```

### Event model (first cut)

| Event | Carries |
|---|---|
| `entry.submitted` | name, kind, description, need, evidence, source ref, submitter |
| `entry.commented`, `entry.comment_resolved` | thread, author, text |
| `entry.reviewed` | verdict, reviewer, criteria notes |
| `entry.graded` | axis scores, grade, grader, method |
| `entry.updated` | changed fields (tags, works with, audience, requires, owners, tagline) |
| `release.published` | source commit, archive digest, files, version per client |
| `entry.deprecated` | reason, replacement |
| `skill.used` | entry, client, user, time (no content) |

Projections: `catalogue` (current entry state), `marketplace.claude` and `marketplace.codex` (what
each client lists), `usage` (counts, last used per user and entry), `review_queue`.

### Built so far

The first events are in (`crates/wolf-pack/src/events.rs`), every type under the `hub.` prefix:

| Event type | Entity | Payload |
|---|---|---|
| `hub.entry.submitted` | `entry:<name>` | the whole entry, and who submitted it |
| `hub.entry.reviewed` | `entry:<name>` | `accepted`, `changes-asked` or `declined`, and the reviewer |
| `hub.entry.deprecated` | `entry:<name>` | the reason |
| `hub.plugin.defined` | `plugin:<name>` | the plugin's display name, version, description, category, audience and contents; the latest wins |

The catalogue, the review queue and the plugin list are folds over the `hub.` history in the CLI,
so the same events give the same catalogue from either backend:

- **Embedded:** `allsource-core` 0.30.2 with `embedded` and `embedded-projections`, data under
  `.wolf-pack/` (WAL and Parquet), WAL synced on every write, `shutdown()` before the process exits.
  Opening the store replays its whole history.
- **HTTP:** a running Core, `POST /api/v1/events` and `GET /api/v1/events/query`, paged 500 at a
  time with `limit` and `offset`. Measured against Core 0.30.2: an event ingested without a
  `tenant_id` is filed under `default`, but a query without one returns nothing, so pack names the
  tenant (`--tenant`, default `default`) on every call.

Routing runs on one local Prime in `--mode http` (the single writer; open question 5), with its
own data directory. `pack index` stores one vector per accepted entry, embedded by Prime from the
entry's name, kind, description and tags; `pack route` searches with the request's own words,
keeps only entries the catalogue offers the client and audience, and applies the floor and gap
(`crates/wolf-pack/src/router.rs`). Prime's routes are under `/api/v1/prime/`; search results
carry the stored id prefixed `vec:`.

`hub.json` keeps only the marketplace's identity; plugins come from `hub.plugin.defined`. A history
moves between stores as JSON lines (`pack export`, `pack import`), which is also how the example
distribution keeps its history reviewable in git.

### Prime

Each entry projects to a `skill` node with its embedding text (name, kind, tagline, description,
tags), `requires` edges to `tool` nodes, and `works_with` and `audience` properties. The router
ranks on the `vectors` cosine list, filtered by client and audience, with the floor and gap
thresholds re-measured on this catalogue.

### Sources

An adapter turns a source into `entry.submitted` / `release.published` events and the files a
release carries. First adapters: a git repository with `skills/<group>/<name>/SKILL.md` (with the
link-following bundler), and an existing Claude or Codex marketplace. A Notion catalogue import is
a one-off migration, not a live source.

### Distribution

Generated from the `marketplace.*` projections: `.claude-plugin/marketplace.json`,
`.agents/plugins/marketplace.json`, each plugin's two manifests, bundles, and the sparse-add list,
committed to a distribution repository that organisation sync and workspace import read.

### Scoping

`audience` (everyone, developers, a named group) and `works_with` filter routing and decide which
bundle an entry ships in. Admin group policies in Claude and Codex enforce it at install time;
the router enforces it at discovery time, with the developer-session proxy when the client does
not identify the user.

## Open questions

1. **Browse and curate UI.** Decided 2026-11-29: no UI. `pack` and the router skill are the only
   surfaces, and curators use a terminal (`pack queue`, `pack review`).
2. **Tenancy.** One AllSource tenant per hub, or one per organisation with hubs inside it?
3. **Comments.** Native events, or keep comments where people already talk (GitHub, Slack) and
   reference them?
4. **Identity for `skill.used`.** Decided 2026-11-30: a pseudonymous install id; usage is off
   unless a hub opts in. Shape: [2026-11-30-usage-stream-design.md](2026-11-30-usage-stream-design.md).
5. **Prime single writer.** Decided 2026-11-29: one Prime in `--mode http` with a data directory of
   its own is the writer; for now it runs locally, later it syncs to a wolven-tech tenant.

## Slices

Classified by confidence, not size (rock: bet it; sand: shape first; water: spike first).

| Slice | Confidence | What moves it up |
|---|---|---|
| Domain types: entry, kind, client, audience, events | built | |
| Git-repo source adapter with link-following bundler | built | |
| Marketplace generation for Claude and Codex, with gates | built | |
| Catalogue events in AllSource Core, embedded and HTTP | built | |
| Routing on Prime with client and audience filters (`pack index`, `pack route`) | built | |
| Router skill shipped in each client's marketplace, calling `pack route` | rock | |
| Thresholds re-measured on a catalogue of real size | sand | a real source imported and reviewed |
| Sync to a hosted tenant | built: Bearer key from `.env`; `task tenant:seed`, `tenant:check`, `tenant:sync-usage`, and `task prime` syncing `prime.*` events | |
| Usage stream and context-hygiene report | shaped: rock except the Codex capture hook (sand) | one trusted Codex hook capture, per [the shape](2026-11-30-usage-stream-design.md) |
| Browse and curate UI | decided: none | |
| Notion catalogue import | sand | one export to test against |
