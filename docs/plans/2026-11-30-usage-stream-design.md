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
| Claude Code | a `Skill` tool call names the skill (`<plugin>:<skill>`) | a `PostToolUse` hook with matcher `Skill`, shipped in the router plugin | the hook mechanism is used in this repo's own `.claude/settings.json`; the `Skill` call's input shape in hook input is **not checked** |
| Codex | the agent reads `…/plugins/cache/<hub>/<plugin>/<version>/skills/<skill>/SKILL.md` with a shell command (observed in both `task demo:codex` logs) | a plugin hook on the shell tool, matching that path | Codex 0.154 runs plugin hooks (observed: `hook: PreToolUse` and `PostToolUse` lines in the demo logs, and a plugin `hooks.json` loaded from Codex's plugin cache); what the hook input carries for a shell call is **not checked** |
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
- **Codex:** the same hook on the shell tool, firing only for a read of a `SKILL.md` under this
  hub's plugin cache. Spike first (water, below).
- **The hook path is a hot path** (`process-ownership`): one spawn per skill load, bounded by a
  short timeout, append-only to a local file, never a network call. The sync is separate.
- **Opt-in at the hub:** a distribution whose `hub.json` does not ask for usage ships the router
  without the hook.

### Store and sync

- Each machine appends to its own local store (`~/.wolf-pack/usage/`, embedded, like the
  catalogue store). Append-only, so two machines never overwrite each other, which was the flaw
  section 11 names.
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
| `hub.entry.used` event, fold, `pack used`, local usage store | rock | |
| Identity: install id | rock | |
| Claude Code capture hook in the router plugin | sand | a spike reading one real `PostToolUse` input for a `Skill` call |
| Codex capture hook | water | a spike: does a hook from a Codex marketplace plugin fire, and what does it get for a shell read of `SKILL.md` |
| `pack usage sync` to Core | rock | |
| `pack hygiene`, both views | rock after the first slice | |
| `hub.route.decided` events | rock | |
| Desktop Chat usage | not possible today | a client that exposes skill use |

## Found while shaping

Codex 0.154 runs plugin hooks (observed above). `client.rs` says only Claude Code runs hooks, and
`pack market` keeps hook plugins (`howl-guard`) out of the Codex marketplace on that basis. That
may now be wrong for Codex. It is its own change: confirm that a hook from a Codex marketplace
plugin fires, then decide per hook event which clients get the plugin.

## Decisions (2026-11-30)

1. **Identity:** the pseudonymous install id in `~/.wolf-pack/id`. Reports say "installs", not
   "users".
2. **Route events:** `pack route` records `hub.route.decided` with the decision, the entries and
   their scores, never the request text.
3. **Off by default:** a distribution records usage only when its `hub.json` asks for it;
   otherwise the router plugin ships without the capture hook and `pack route` records nothing.
   Curators of a hub that opts in can read per-entry counts across every install from its Core.
