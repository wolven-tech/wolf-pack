<div align="center">

# wolf-pack

**A skill hub for any source of agent skills.**<br>
Review skills into a catalogue, route a request to the one that fits, and ship each to the clients
and people it is for, with every step an event in AllSource.

[![Rust](https://img.shields.io/badge/Rust-2024-000000?logo=rust&logoColor=white)](rust-toolchain.toml)
[![MSRV](https://img.shields.io/badge/MSRV-1.97.1-informational)](rust-toolchain.toml)
[![license](https://img.shields.io/badge/license-proprietary-lightgrey)](LICENSE)
[![AllSource Core](https://img.shields.io/badge/AllSource_Core-0.30.2-FF6B35)](https://github.com/all-source-os/all-source)
[![AllSource Prime](https://img.shields.io/badge/AllSource_Prime-0.30.2-FF6B35)](https://github.com/all-source-os/all-source)

[![Claude Code](https://img.shields.io/badge/Claude_Code-plugins-D97757?logo=anthropic&logoColor=white)](#install-in-a-client)
[![Codex](https://img.shields.io/badge/Codex-plugins-000000?logo=openai&logoColor=white)](#install-in-a-client)
[![Claude Desktop](https://img.shields.io/badge/Claude_Desktop-plugins-D97757?logo=anthropic&logoColor=white)](#install-in-a-client)

[![Rust, Git, GitHub, Bash, Markdown, macOS, Docker](https://skillicons.dev/icons?i=rust,git,github,bash,md,apple,docker)](https://skillicons.dev)

[Quick start](#quick-start) · [Demo](docs/guides/demo.md) · [Examples](examples/README.md) · [Design](docs/plans/2026-11-28-allsource-hub-design.md) · [Docs](#docs)

</div>

---

**wolf-pack turns a folder of skills into a hub people can find things in.**
`pack` reads a source of skills, takes them through review, bundles the accepted ones into
plugins, and writes the marketplaces Claude and Codex install from. Every plugin it generates
ships with a router skill: ask the agent for help with a task, and the router picks the hub skill
that fits, for that client and that person, and installs it.

![pack catalogue and pack route: the example catalogue, a meeting request routed to trail-notes, a lint request routed to den-lint for a developer in Codex, and the same lint request finding no fit in Claude Desktop Chat](docs/images/route.png)

| Capability | What it means |
|---|---|
| **Catalogue as events** | Submissions, verdicts and plugin definitions are AllSource events: an embedded store, or a running Core over HTTP. The catalogue, the review queue and the plugin list are folds over the history |
| **Review gate** | Only accepted entries reach the router or a marketplace. A resubmitted source adds nothing new |
| **Routing** | `pack index` embeds each accepted entry in AllSource Prime; `pack route` ranks a request by cosine, uses the best above 0.33, asks when two are within 0.03, and says so when nothing fits |
| **Client awareness** | Hooks and output styles run only in Claude Code, so Codex and Desktop Chat are never offered them; each client gets its own install command |
| **Audience scoping** | An entry is for everyone, for developers, or for a named group, and is offered only to them |
| **Generated marketplaces** | One `pack market` writes the Claude and Codex marketplaces, both manifests per plugin, the install guide and the router plugin; `--check` fails on drift |
| **Bundling** | `pack bundle` copies a skill and every rule it links to into a plugin, keeps links working, and refuses a link that leaves the bundle |

## Quick start

| | |
|---|---|
| **Rust** | `1.97.1`, pinned in `rust-toolchain.toml` |
| **Task runner** | [`task`](https://taskfile.dev) |
| **AllSource Prime** | `allsource-prime` 0.30.2, for routing only |
| **A client** | Claude Code or Codex, signed in, for the demo |

```bash
git clone git@github.com:wolven-tech/wolf-pack.git && cd wolf-pack
task hooks    # once per clone
task check    # fmt, clippy -D warnings, tests
```

The catalogue needs nothing running: the default store is embedded under `.wolf-pack/`. Routing
needs a Prime:

```bash
task prime   # allsource-prime --mode http on :3905; syncs to the hosted tenant when .env names one
```

### A hosted tenant

Put the tenant in a `.env` at the repository root (gitignored, mode 600):

```dotenv
ALLSOURCE_API_KEY=…
ALLSOURCE_CORE_URL=https://api.all-source.xyz
ALLSOURCE_TENANT_ID=…
```

`pack --core <url>` sends the key as `Authorization: Bearer`, read from `ALLSOURCE_API_KEY` in the
environment and never from a flag. Then:

```bash
task tenant:seed         # import the example history once (refuses a tenant that already has hub events)
task tenant:check        # queue, catalogue and market --check, read back from the tenant
task tenant:sync-usage   # send this machine's uses, then the curator view from the tenant
```

## The end-to-end demo

```bash
task demo         # Claude Code
task demo:codex   # Codex
```

Each builds a hub from nothing in a temp folder and uses it from a real agent: it submits and
reviews [`examples/howl-skills`](examples/howl-skills), defines three plugins, bundles, generates
the marketplaces and indexes the catalogue. Then one session asks the hub for a meeting write-up
skill, and the router finds `trail-notes` and installs its plugin; a second session uses it on a
transcript. Both clean up after themselves. Steps, recorded runs and what they do not cover:
[docs/guides/demo.md](docs/guides/demo.md).

<table>
<tr><th>Claude Code</th><th>Codex</th></tr>
<tr>
<td><img src="docs/images/demo.png" alt="task demo in Claude Code: the hub is built, a session routes to trail-notes and installs trail-pack, and a second writes up the meeting with it"></td>
<td><img src="docs/images/demo-codex.png" alt="task demo:codex: the same hub added to Codex, a codex exec session installs trail-pack through the router, and a second writes up the meeting with trail-notes"></td>
</tr>
</table>

## What it does

| Stage | Command | Result |
|---|---|---|
| Read a source | `pack scan <source>` | every skill with its audience, clients and tags, read from `SKILL.md` frontmatter |
| Submit | `pack submit <source> --as <who>` | one `hub.entry.submitted` per new skill |
| Review | `pack review <name> accept\|changes\|decline` | a verdict; `pack queue` lists every submission and its latest verdict |
| Define plugins | `pack plugin define <name> ...` | what each plugin is called, who it is for and what it contains |
| Bundle | `pack bundle <source> <plugin>` | the skills a plugin lists and every file they link to |
| Generate | `pack market <dist>` | both marketplaces, the manifests, `INSTALL.md` and `<hub>-router` |
| Index | `pack index` | each accepted entry embedded in Prime |
| Route | `pack route "<request>" --client <c> --audience <a>` | `use <skill>`, `ask <a> or <b>`, or `no fit` |
| Move history | `pack export` / `pack import` | the events as JSON lines, so a history is reviewable in git and loads into any store |
| Record use | `"usage": true` in `hub.json`, then the router's hook runs `pack used` | one `hub.entry.used` per load of a hub skill in Claude Code: skill, client, a random install id, time; never the request |
| Read use | `pack usage [--days <n>]` | per entry: uses in the window, all uses, last used, installs |
| Share use | `pack usage sync` (with `--store` or `--core`) | this machine's uses not yet sent, appended to the hub's store |
| Hygiene, personal | `pack hygiene --hub <name>` | each installed plugin of that hub in Claude Code and Codex against this machine's use: keep, or the exact uninstall; "no signal" where nothing can be judged |
| Hygiene, curator | `pack hygiene --curator` | each catalogue entry against the uses in the store: keep, deprecate candidate, or unknown when Desktop Chat can use it |
| Codex use | `pack usage import-codex --hub <hub> --plugins <a,b>` | reads Codex's session files for reads of the hub's `SKILL.md` files; Codex runs no plugin hooks |
| Desktop Chat | `pack --store <abs> mcp <dist>` | an MCP server for a client with no shell: `route`, `get_skill` (the bundled skill) and `record_use` |
| Why a route | `pack route … --scores` | the five best offered entries with their cosine |

`--core http://localhost:3900` points any catalogue command at a running Core instead of the
embedded store; `--tenant` names the tenant.

### Install in a client

`pack market` writes the install for each client into the distribution's `INSTALL.md` and into
the router skill:

| Client | Install |
|---|---|
| Claude Code | `claude plugin marketplace add <dist>` then `claude plugin install <plugin>@<hub>` |
| Codex | `codex plugin marketplace add <dist>` then `codex plugin add <plugin>@<hub>`; hook plugins are left out |
| Claude Desktop Chat | Customize → Plugins; no shell, so the router chooses from its plugin table by description |

## How it works

```mermaid
flowchart LR
  S[Skill source<br/>SKILL.md + rules] -->|pack submit| E[(AllSource Core<br/>hub.* events)]
  R[Reviewer] -->|pack review| E
  E -->|fold| C[Catalogue]
  C -->|pack index| P[(AllSource Prime<br/>vectors)]
  C -->|pack bundle + pack market| M[Marketplaces<br/>Claude + Codex]
  M -->|install| A[Agent with<br/>hub-router skill]
  A -->|pack route| P
  A -->|install the pick| M
```

The event schema, the folds, the routing thresholds and the decisions behind them are in the
[design](docs/plans/2026-11-28-allsource-hub-design.md). Every capability a hub needs, and which
of them wolf-pack covers, is in [hub capabilities](docs/concepts/hub-capabilities.md).

## Limits

| Gap | Where | Why |
|---|---|---|
| Routing thresholds rest on 33 requests | `crates/wolf-pack/src/router.rs` | floor 0.33 and gap 0.03 were measured on one real 33-entry catalogue ([report](docs/reports/2026-11-30-routing-thresholds.md)); re-measure from recorded route decisions as they accumulate |
| One Prime writer | `pack index` | Prime in `--mode http` is the single writer; two hubs indexing one Prime overwrite each other's entries |
| One hosted tenant, set up by hand | `.env`, `task tenant:*`, `task prime` | the key, Core URL and tenant come from a gitignored `.env`; seeding, read-back, usage sync and Prime sync are tasks, not a deploy |
| Desktop Chat calls the MCP tools only when asked | `pack mcp` | Desktop connects the server and lists its tools; in the one Chat test the model did not call them unprompted. Through Claude Code the same server routed, served the skill and recorded the use |
| Codex use is counted after the fact | `pack usage import-codex` | Codex 0.154 has removed plugin hooks (`codex features list`: `plugin_hooks removed`), so its uses come from its session files when the import runs, not as they happen |
| No CI | `.githooks/` | GitHub Actions is off for this repository; the checks run from the git hooks (`task hooks`) |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). The gate is `task check`, run by the pre-commit hook.
Rules for agents working here are in [AGENTS.md](AGENTS.md) and `.claude/rules/`; which of them
is enforced where is in [docs/guides/repo-rules.md](docs/guides/repo-rules.md).

## Docs

| Document | What it is |
|---|---|
| [docs/concepts/hub-capabilities.md](docs/concepts/hub-capabilities.md) | Every capability a skill hub has, from catalogue and review to routing, scoping, marketplaces, bundling, usage and gates |
| [docs/plans/2026-11-28-allsource-hub-design.md](docs/plans/2026-11-28-allsource-hub-design.md) | The hub on AllSource: event model, projections, Prime routing, source adapters, marketplaces, open questions |
| [docs/guides/demo.md](docs/guides/demo.md) | `task demo` and `task demo:codex`: what they need, what they do, recorded runs |
| [docs/guides/repo-rules.md](docs/guides/repo-rules.md) | The git and review rules and the layer that enforces each |
| [examples/README.md](examples/README.md) | The fictional `howl` hub: a skill source, its plugins and what `pack` makes of them |
| [AGENTS.md](AGENTS.md) | Orientation for agents working in this repository |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability, and what is in scope |

The screenshots are recorded from real runs by `task screens:route`, `task screens:claude` and
`task screens:codex`.

## License

Proprietary. See [LICENSE](LICENSE).
