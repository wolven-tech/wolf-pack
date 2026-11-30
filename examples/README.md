# Examples

Fictional skill sources and what `pack` makes of them. Tests read these folders, so a change here
shows up in `task test`.

## howl-skills

A git source with three skills, one per audience:

| Skill | Audience | Works with |
|---|---|---|
| `skills/shared/trail-notes` | everyone | every client |
| `skills/shared/den-lint` | developers | Claude Code, Codex (it needs `cargo`) |
| `skills/internal/first-howl` | the `new-joiners` group | every client |

The hub fields sit in each `SKILL.md`'s frontmatter beside `name` and `description`:

```yaml
audience: developers
works-with: claude-code, codex
requires: cargo
tags: rust, code style
```

Everything the source holds becomes a Proposed entry:

```console
$ pack scan examples/howl-skills
name         audience     works with                     source
first-howl   new-joiners  claude-code,claude-chat,codex  skills/internal/first-howl/SKILL.md
den-lint     developers   claude-code,codex              skills/shared/den-lint/SKILL.md
trail-notes  everyone     claude-code,claude-chat,codex  skills/shared/trail-notes/SKILL.md
```

What a router offers depends on the client and who is asking. Someone in Claude Desktop Chat with
no group sees only the skill for everyone:

```console
$ pack scan examples/howl-skills --client claude-chat --audience everyone
name         audience  works with                     source
trail-notes  everyone  claude-code,claude-chat,codex  skills/shared/trail-notes/SKILL.md
```

A developer in Codex also gets the developer skill, and still not the new joiners' one:

```console
$ pack scan examples/howl-skills --client codex --audience developers
name         audience    works with                     source
den-lint     developers  claude-code,codex              skills/shared/den-lint/SKILL.md
trail-notes  everyone    claude-code,claude-chat,codex  skills/shared/trail-notes/SKILL.md
```

The output is tab-separated; the columns are aligned here for reading.

## howl-plugins/den-pack

A plugin built from `howl-skills`. Its `bundle.json` lists the skills it ships:

```json
{ "skills": ["den-lint"] }
```

`den-lint` links `../../rules/lint-allowances.md`, which links `lint-review.md`, so the bundle
carries both rules beside the skill, in the layout an install has, and no link is rewritten:

```console
$ pack bundle examples/howl-skills examples/howl-plugins/den-pack
examples/howl-plugins/den-pack: wrote 3 files

$ find examples/howl-plugins/den-pack -type f
examples/howl-plugins/den-pack/bundle.json
examples/howl-plugins/den-pack/rules/lint-allowances.md
examples/howl-plugins/den-pack/rules/lint-review.md
examples/howl-plugins/den-pack/skills/den-lint/SKILL.md
```

The copies are committed, because a marketplace ships only what is in the repository. A copy that
drifts from its source fails the check, and a test runs the same check on every `task check`:

```console
$ pack bundle --check examples/howl-skills examples/howl-plugins/den-pack
examples/howl-plugins/den-pack: 3 files match the source

$ touch examples/howl-plugins/den-pack/rules/hand-edit.md
$ pack bundle --check examples/howl-skills examples/howl-plugins/den-pack
not from the source: rules/hand-edit.md
regenerate: pack bundle examples/howl-skills examples/howl-plugins/den-pack
```

A skill linking a skill outside the bundle, or a file that does not exist, fails the build with
the file and the link named.

## howl-plugins: the distribution

`examples/howl-plugins` is a whole distribution: a marketplace people add to Claude and Codex. Its
`hub.json` holds only the marketplace's identity (name, title, owner, repository, brand colour)
and `"usage": true`, which makes the router plugin ship the hook that records each use of a howl
skill in Claude Code. Everything else comes from the hub's events in `AllSource`.

### The catalogue: submit, review, define

`pack` keeps the catalogue as events in `AllSource`: an embedded store under `.wolf-pack/` by
default, or a running Core with `--core http://localhost:3900`. This is how the example's history
was made, against a scratch store:

```console
$ pack --store /tmp/howl-store submit examples/howl-skills --as ada
submitted: first-howl, den-lint, trail-notes

$ pack --store /tmp/howl-store review trail-notes accept --as grace
trail-notes: Accepted
$ pack --store /tmp/howl-store review den-lint accept --as grace
den-lint: Accepted
$ pack --store /tmp/howl-store review first-howl changes --as grace
first-howl: ChangesAsked

$ pack --store /tmp/howl-store queue
name         verdict       audience     source
first-howl   ChangesAsked  new-joiners  skills/internal/first-howl/SKILL.md
den-lint     Accepted      developers   skills/shared/den-lint/SKILL.md
trail-notes  Accepted      everyone     skills/shared/trail-notes/SKILL.md

$ pack --store /tmp/howl-store catalogue
name         audience    works with                     source
den-lint     developers  claude-code,codex              skills/shared/den-lint/SKILL.md
trail-notes  everyone    claude-code,claude-chat,codex  skills/shared/trail-notes/SKILL.md

$ pack --store /tmp/howl-store plugin define den-pack --display-name "Den: lint" --version 0.1.0 \
    --description "Workspace lints for Rust repositories, with the allowance rules they follow." \
    --category Coding --audience developers --contains skills
defined plugin den-pack 0.1.0
```

`trail-pack` (skills, for everyone) and `howl-guard` (hooks, for developers) are defined the same
way. Submitting the same source again adds nothing. Every command opens the store, writes, and
flushes it on exit, so the history survives between runs.

`pack export examples/howl-plugins/events.jsonl` wrote the nine events as JSON lines, committed so
the history is reviewable; `pack import` loads them into any store, embedded or a running Core.

| Plugin | Contains | For |
|---|---|---|
| `trail-pack` | skills (bundled `trail-notes`) | everyone |
| `den-pack` | skills (bundled `den-lint` and its rules) | developers |
| `howl-guard` | a hook, written by hand | developers |

### The marketplaces

`pack market` writes everything else from `hub.json` and the plugins the events define:

```console
$ pack market examples/howl-plugins
examples/howl-plugins: wrote 12 files
```

| Generated | What it holds |
|---|---|
| `howl-router/skills/howl/SKILL.md` | the router skill `pack market` adds to every distribution, named after the hub: name the client and audience, run `pack route`, act on the answer; a table of every plugin, its skills and its install per client, which a client without a shell chooses from by description. `pack market` owns the `howl-router` folder whole: it clears it before writing, and `--check` names any file in it that it did not generate |
| `howl-router/hooks/hooks.json` | written because `hub.json` asks for usage: a `PostToolUse` hook on `Skill|Bash` that runs `pack used --hook auto --hub howl --plugins trail-pack,den-pack,howl-guard`. A `Skill` call in Claude Code, or a `Bash` read of a howl skill's `SKILL.md` under Codex's plugin cache, becomes one `hub.entry.used` line in `~/.wolf-pack/usage.jsonl`; nothing else from the hook input is kept, and `pack usage` reads it back. With usage on, the router skill also runs `pack route … --record`, which appends the decision and its scores (never the request) as `hub.route.decided` |
| `.claude-plugin/marketplace.json` | `howl-router` and the three defined plugins; `howl` is the heading Claude shows and the suffix in `den-pack@howl` |
| `.agents/plugins/marketplace.json` | `howl-router`, `trail-pack` and `den-pack`: Codex runs no hooks, so `howl-guard` is left out; the title Codex shows is "Howl Skills Hub" |
| `<plugin>/.claude-plugin/plugin.json` | display name, version, description, author, for each plugin |
| `<plugin>/plugin.json` | the Codex display fields, for the Codex plugins |
| `INSTALL.md` | the install command per plugin and client, and the Codex sparse add listing exactly the Codex plugins |

Installed, the router reaches the model as `howl-router:howl`. The skill carries the hub's name
because a client with another hub's router installed picks between them by name: while it was
called `route`, a Claude Code that also had a different hub's `hub` router chose that one for "is
there a Howl Skills Hub skill for…". `task demo` runs the whole path in Claude Code; see
[docs/guides/demo.md](../docs/guides/demo.md).

Real clients read it the same way. `claude plugin validate --strict` passes; a scratch Claude
installs `den-pack@howl` and `howl-guard@howl`; a scratch Codex lists `trail-pack@howl` and
`den-pack@howl`, never `howl-guard`, and installs `den-pack`.

`pack market --check examples/howl-plugins` fails on a missing or stale generated file. A test
imports `events.jsonl` and runs the same check, with the bundle checks, on every `task check`.

The same history through a running Core (`ghcr.io/all-source-os/allsource-core-community`, 0.30.2)
gives the same result: `pack --core http://localhost:3900 import examples/howl-plugins/events.jsonl`,
then `queue`, `catalogue` and `market --check` all read it back over HTTP.

### Routing a request

With Prime in HTTP mode (`allsource-prime --mode http --data-dir ~/.prime/wolf-pack`, port 3905),
`pack index` embeds every accepted entry and `pack route` picks one for a request, offering only
what the client and audience may use:

```console
$ pack index
indexed 2 entries in Prime

$ pack route "write up the meeting we just had" --client claude-chat --audience everyone
use trail-notes	0.536

$ pack route "tighten the clippy lints on my rust workspace" --client codex --audience developers
use den-lint	0.737

$ pack route "tighten the clippy lints on my rust workspace" --client claude-chat --audience everyone
no fit; closest trail-notes at 0.013, below 0.33

$ pack route "bake a sourdough loaf" --client codex --audience developers
no fit; closest trail-notes at 0.063, below 0.33

$ pack route "onboard me, I'm new here" --client codex --audience new-joiners
no fit; closest trail-notes at 0.203, below 0.33
```

`den-lint` is for developers in Claude Code or Codex, so Desktop Chat never sees it. `first-howl`
has changes asked, so it is not in the catalogue and cannot be routed to. The numbers are cosine
similarity; the floor (0.33) and the tie gap (0.03) were measured on a real 33-entry catalogue
([report](../docs/reports/2026-11-30-routing-thresholds.md)). `--scores` prints the five best
offered entries with their cosine instead of a decision.
