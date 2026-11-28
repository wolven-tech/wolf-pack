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

1. **Browse and curate UI.** Extend AllSource's web dashboard with catalogue pages, render a static
   site from the projection, or make the router plus a CLI the only surface? Decides who can curate
   without a terminal.
2. **Tenancy.** One AllSource tenant per hub, or one per organisation with hubs inside it?
3. **Comments.** Native events, or keep comments where people already talk (GitHub, Slack) and
   reference them?
4. **Identity for `skill.used`.** Per-user streams need a user id the client hook can see without
   collecting more than name and time.
5. **Prime single writer.** Each local session starts its own Prime and only the first writes; the
   hub needs one shared HTTP-mode Prime or Core as the writer.

## Slices

Classified by confidence, not size (rock: bet it; sand: shape first; water: spike first).

| Slice | Confidence | What moves it up |
|---|---|---|
| Domain types: entry, kind, client, audience, events | rock | |
| Git-repo source adapter with link-following bundler | rock | the first hub's bundler is the reference |
| Marketplace generation for Claude and Codex, with gates | rock | |
| Catalogue events and projections in AllSource Core | sand | settle the event schema against one real catalogue |
| Router skill on Prime with client and audience filters | sand | re-measure thresholds on a wolf-pack catalogue |
| Usage stream and context-hygiene report | sand | open question 4 |
| Browse and curate UI | water | spike open question 1 |
| Notion catalogue import | sand | one export to test against |
