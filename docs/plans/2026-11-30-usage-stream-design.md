# Shape: the usage stream and the context-hygiene report

Status: shaped; decisions taken 2026-11-30 (end of this doc). Parent design:
[2026-11-28-allsource-hub-design.md](2026-11-28-allsource-hub-design.md), open question 4.
Capabilities it serves: [hub-capabilities.md](../concepts/hub-capabilities.md) sections 11 and 12.

## The problem

A hub only grows. Curators cannot tell which entries are used, so nothing is ever deprecated, and
a person cannot tell which of the plugins they installed earn their place in every session's
context. Two questions need an answer from data:

1. **For curators:** which accepted entries has nobody used in 30 days, and which are used by
   whom (counted, not named), in which client?
2. **For a person:** which hub plugins do I have installed that I have not used in 30 days, and
   what is the exact command that removes each?

## What exists today

- Nothing in wolf-pack records use. The design lists a `skill.used` event and a `usage`
  projection; neither is built.
- `hub-capabilities.md` section 11 describes a hook in the router's plugin that logs each skill
  run to a local file. No such hook is in grimoire (searched `skills/`, `plugins/`, `tools/`,
  `docs/` for usage, invocation and last-used logging on 2026-11-30: none). The Notion hub was not
  checked.
- grimoire's context-hygiene skill (`docs/proposals/2026-11-20-context-hygiene-hub-entry.md` in
  grimoire) audits one person's Claude Code from local transcripts: always-on cost per item, uses
  in 30 days, and a verdict per item (keep, scope, disable, retire, investigate). It sees Claude
  Code only, one machine only, and only as far back as the transcripts on disk.

wolf-pack should not rebuild that audit. It owns what the audit cannot see: use across machines
and clients, and use of hub entries by everyone, for the curator.

## What each client lets us observe

| Client | Signal | How | Status |
|---|---|---|---|
| Claude Code | a `Skill` tool call names the skill (`<plugin>:<skill>`) | a `PostToolUse` hook with matcher `Skill`, shipped in the router plugin | **observed** (spike, 2026-11-30): a hook in one plugin fires for another plugin's skill, with `tool_name: "Skill"` and `tool_input.skill: "trail-pack:trail-notes"` |
| Codex | the agent reads `…/plugins/cache/<hub>/<plugin>/<version>/skills/<skill>/SKILL.md` with a shell command (observed in both `task demo:codex` logs and the spike) | a plugin hook on the shell tool, matching that path | **observed** (spike): a marketplace plugin's hooks run only after the person trusts them; Codex records a `trusted_hash` per hook under `[hooks.state]` in `config.toml`, and an untrusted hook is skipped without a word. What the hook input carries for a shell call is **not checked** |
| Claude Desktop Chat, claude.ai | none: no hooks, no shell | | no signal; the report says so rather than counting zero |
| any client, through the router | `pack route` decided `use <entry>` for a request | `pack route` itself appends an event | in our own code; no client support needed |

Two consequences:

- **"Used" means loaded, not useful.** A hook sees the skill being read, not whether it helped.
  That is the same signal grimoire's audit counts, and it is enough for "unused in 30 days".
- **Desktop Chat is invisible.** An entry used only there looks unused. The report marks entries
  that Chat can use, so a curator does not deprecate them on zero counts alone.

## Shape

### Events

| Event | Entity | Payload | Never carries |
|---|---|---|---|
| `hub.entry.used` | `entry:<name>` | `client`, `user` (pseudonymous id), `at`, `via` (`hook` or `route`) | request text, file paths, project names, transcript content |
| `hub.route.decided` | `route` | `client`, `audience`, `decision` (`use`, `ask`, `no-fit`), the entry or entries, the cosine scores | the request text |

`hub.route.decided` is the data the threshold slice needs: score distributions per decision on a
real catalogue, without storing what anyone asked.

### Capture

- **`pack used <plugin>:<skill> --client <c>`** appends one `hub.entry.used` to a local store. The
  hooks call it; nothing else does.
- **Claude Code:** the router plugin ships a `PostToolUse` hook, matcher `Skill`, that calls
  `pack used` only when the skill belongs to a plugin of this hub. Every other skill is ignored.
  The hook input also carries `tool_input.args` (the person's own words), `cwd`,
  `transcript_path` and `session_id`; `pack used` reads `tool_input.skill` and nothing else.
- **Codex:** the same hook on the shell tool, firing only for a read of a `SKILL.md` under this
  hub's plugin cache. It runs only once the person trusts it, so the router's install step must
  say so, and the report must treat "no Codex events" as "maybe not trusted", not "unused".
- **The hook path is a hot path** (`process-ownership`): one spawn per skill load, bounded by a
  short timeout, append-only to a local file, never a network call. The sync is separate.
- **Opt-in at the hub:** a distribution whose `hub.json` does not ask for usage ships the router
  without the hook.

### Store and sync

- Each machine appends to its own `~/.wolf-pack/usage.jsonl`, one event per line in the format
  `pack import` reads. A JSON-lines append, not an embedded store, because the hook runs on every
  skill load and opening an embedded store replays its whole history. Append-only, so two
  machines never overwrite each other, which was the flaw section 11 names.
- **`pack usage sync --core <url> --tenant <id>`** sends the events not yet sent to the hub's
  Core. Run by hand or by a scheduler; never by the hook.

### Identity (open question 4)

A per-user stream needs a user id the hook can see. Options:

| Option | For | Against |
|---|---|---|
| **Pseudonymous install id**: a random id written once to `~/.wolf-pack/id` | no personal data; works in every client and on every machine; no account needed | one person on two machines counts as two users unless they copy the id |
| Hash of `git config user.email` | stable across machines for developers | developers only; linkable back to the person by anyone who hashes the email; personal data in practice |
| The client's account id | the real user | not exposed to hooks in Claude Code or Codex as far as checked (**not checked** in depth) |

Decided: the install id. Counts stay honest for "unused for 30 days" (any user counts), and
"distinct users" becomes "distinct installs", stated as such in the report.

### Projections and the report

- `usage`: per entry, uses in 30 days, uses in all history, last used, distinct installs, per
  client. Per install, the same per entry.
- **`pack hygiene`** (read-only, writes Markdown):
  - **Curator view** (`--hub`): accepted entries with no use in 30 days, split by "Chat can use it"
    (invisible use) and "installed inside the window" (too new to judge); the top entries by use.
    Verdicts: keep, watch, deprecate-candidate. Each deprecate-candidate names the exact
    `pack deprecate <name> --reason …` to run (a new command over the existing
    `hub.entry.deprecated` event); nothing is deprecated by the report.
  - **Personal view** (default): the hub plugins installed in this machine's Claude Code
    (`claude plugin list --json`) and Codex (`codex plugin list`), against this install's usage.
    Verdicts: keep, disable, uninstall, each with the exact command. For always-on cost, rules and
    everything outside the hub, it points to the context-hygiene skill instead of duplicating it.
- The same labels as the hygiene skill: observed, inferred, not checked; and the date range the
  events cover.

## Slices

| Slice | Confidence | What moves it up |
|---|---|---|
| `hub.entry.used` event, fold, `pack used`, local usage store | built | |
| Identity: install id | built | |
| Claude Code capture hook in the router plugin | built | |
| Codex capture | built from session files: `pack usage import-codex` reads `~/.codex/sessions/**/rollout-*.jsonl` for tool calls reading a hub `SKILL.md`, records each with its call id as `ref`, and skips ids already recorded. The hook path is dead: Codex 0.154 lists `plugin_hooks` as removed | |
| Desktop Chat capture | built: `pack mcp <dist>` serves `route`, `get_skill` and `record_use` over stdio; through Claude Code a session routed, followed the skill and recorded the use as `claude-chat` via `mcp`; Desktop connects it and lists the tools | a Chat that calls the tools unprompted |
| `pack usage sync` to a store or Core | built: one offset per target in `~/.wolf-pack/usage.synced` | |
| `pack hygiene`, both views | built; a hub with no recorded use on this machine gets "no signal", never "uninstall" | |
| `hub.route.decided` events | built: `pack route … --record`, which the router skill runs when the hub opts in | |
| Desktop Chat usage | not possible today | a client that exposes skill use |

## Codex and Desktop Chat, as built (2026-11-30)

- **Codex has no plugin hooks.** `codex features list` on 0.154 shows `plugin_hooks removed false`.
  That explains the trust attempts below: no trust would have made a plugin's hook run. Codex
  does keep every tool call in its session files, so `pack usage import-codex` reads those
  instead, after the fact and with no trust step. In `task demo:codex` it read 13 sessions and
  found the one read of `trail-notes/SKILL.md`.
- **Desktop Chat gets an MCP server.** It has no hooks and no shell but does run local MCP
  servers. `pack mcp <dist>` answers `route` (naming the plugin), returns the bundled skill from
  `get_skill` so the person need not install it, and records `record_use` as `claude-chat` via
  `mcp`. The router skill tells a shell-less client to use these tools when they are connected.

## Found while shaping

Codex 0.154 runs plugin hooks (observed above). `client.rs` says only Claude Code runs hooks, and
`pack market` keeps hook plugins (`howl-guard`) out of the Codex marketplace on that basis. That
may now be wrong for Codex, with one condition the spike found: a Codex plugin's hooks do nothing
until the person trusts them.

Checked on 2026-11-30 and left as it is: hook plugins stay out of the Codex marketplace. A scratch
marketplace with `howl-guard`, the router's usage hook and a probe was installed into a real Codex
twice. The person approved the hooks in the Codex desktop app; `~/.codex/config.toml` gained no
`[hooks.state]` entry for them and `codex exec` still skipped them. The terminal UI did not offer
to trust them at all. A plugin whose only job is a hook would install and do nothing, so offering
it would be worse than leaving it out.

What a trusted hook would receive is known indirectly: the person's own `~/.codex/hooks.json` runs
`claude-guard bash-hygiene` on matcher `Bash`, which reads `tool_input.command`
(`tools/claude-guard/src/bash_hygiene.rs:359` in grimoire), and it blocked and quoted a Codex
shell command in the demo log. So Codex names its shell tool `Bash` and passes the command there,
which is what `from_codex_hook` parses (inferred, not captured).

## Spikes run (2026-11-30)

- **Claude Code:** a project skill and a `--plugin-dir` copy of `trail-pack`, with a
  `PostToolUse` hook on `Skill` writing its input to a file, first in project settings, then in a
  separate plugin. Both fired; the skill arrived as `probe-notes` and `trail-pack:trail-notes`.
- **Codex:** a scratch marketplace with `trail-pack` and a plugin whose `PreToolUse` and
  `PostToolUse` hooks append their input to a file, installed into the user's Codex and removed
  afterwards. The agent read `trail-notes/SKILL.md`; neither hook wrote anything. The config
  showed trust entries for other plugins' hooks and none for the probe. A run with Codex's trust
  check bypassed was not made, so the shell hook's input remains unchecked.

## Decisions (2026-11-30)

1. **Identity:** the pseudonymous install id in `~/.wolf-pack/id`. Reports say "installs", not
   "users".
2. **Route events:** `pack route` records `hub.route.decided` with the decision, the entries and
   their scores, never the request text.
3. **Off by default:** a distribution records usage only when its `hub.json` asks for it;
   otherwise the router plugin ships without the capture hook and `pack route` records nothing.
   Curators of a hub that opts in can read per-entry counts across every install from its Core.
