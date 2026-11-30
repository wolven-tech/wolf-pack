# The end-to-end demo

`task demo` and `task demo:codex` build a skill hub from nothing and use it from a real agent: a
skill source is submitted and reviewed, plugins are defined and bundled, the marketplaces are
generated, the catalogue is indexed for routing (`task demo:hub`, shared by both), and then two
agent sessions run, in Claude Code or in Codex. The first asks the hub for a skill and installs
what the router picks; the second uses the installed skill.

## What it needs

- A Prime in HTTP mode on port 3905:
  `allsource-prime --mode http --data-dir ~/.prime/wolf-pack --port 3905`. The task checks
  `/health` first and stops with that command if nothing answers.
- For `task demo`: `claude` on `PATH`, signed in. The sessions run with `claude -p` and only the
  tools they need: session one may run `pack route`, `git rev-parse` and `claude plugin install`;
  session two may only read files.
- For `task demo:codex`: `codex` on `PATH`, signed in, and no `howl` marketplace already added.
  Session one runs `codex exec` in the `workspace-write` sandbox with network on (for Prime) and
  the Codex home added as writable, so `codex plugin add` can install; session two runs
  `read-only`. The model is `gpt-5.6-sol` unless `MODEL=` names another: a ChatGPT account
  refuses some models a Codex config may default to.
- Nothing else. The catalogue is an embedded AllSource store in the demo project's `.wolf-pack/`;
  no Core server and no tenant are involved.

## What it does

Everything happens in a fresh `mktemp -d` folder (`$DEMO` below), from copies of
`examples/howl-skills` (the source), `hub.json`, the two `bundle.json` files and the hand-written
`howl-guard` hook. Nothing generated is copied in.

| Step | Commands | Result |
|---|---|---|
| 1. Submit and review | `pack submit ../skills --as ada`, then `pack review … --as grace` | 3 entries submitted; `trail-notes` and `den-lint` accepted, `first-howl` sent back with changes asked |
| 2. Define plugins | `pack plugin define` for `trail-pack`, `den-pack`, `howl-guard` | three `hub.plugin.defined` events |
| 3. Build the distribution | `pack bundle` twice, `pack market ../dist` | the bundles, both marketplaces, the manifests, `INSTALL.md` and the `howl-router` plugin; `diff -r` against `examples/howl-plugins` must find nothing |
| 4. Index | `pack index` | the two accepted entries embedded in Prime |
| 5. Add the hub | `claude plugin marketplace add $DEMO/dist --scope project`, `claude plugin install howl-router@howl --scope project` | the router enabled in the demo project only |
| 6. Session one | `claude -p "Is there a Howl Skills Hub skill for writing up the meeting we just had? …"` | the agent loads `howl-router:howl`, runs `pack route`, and installs `trail-pack@howl` at project scope |
| 7. Session two | `claude -p "Write up the meeting in standup.txt. …"` | the agent uses `trail-pack:trail-notes` on `examples/demo/standup.txt`, a fictional transcript |
| 8. Usage | `pack usage`, with `WOLF_PACK_HOME` in the demo folder | the router's hook recorded session two's load: `trail-notes 1 1 <today> 1`. The router's own skill is not counted |
| 9. Hygiene | `pack usage sync`, `pack hygiene --curator`, `pack hygiene --hub howl` | the use lands in the demo's catalogue store; the curator view says `trail-notes` keep and `den-lint` deprecate candidate; the personal view says `trail-pack` keep |

When the task ends, deferred steps uninstall both plugins and remove the `howl` marketplace.
Project scope keeps the plugins out of other projects, but Claude Code still records the
marketplace and the installs in the user's plugin files, so the cleanup matters.

### In Codex

`task demo:codex` runs the same steps 1 to 4, then:

| Step | Commands | Result |
|---|---|---|
| 5. Add the hub | `codex plugin marketplace add $DEMO/dist`, `codex plugin add howl-router@howl` | the router in the user's Codex; Codex has no project scope |
| 6. Session one | `codex exec "Is there a Howl Skills Hub skill for writing up the meeting we just had? …"` | the agent reads `howl-router/skills/howl/SKILL.md`, runs `pack route … --client codex --audience developers`, and runs `codex plugin add trail-pack@howl` |
| 7. Session two | `codex exec --sandbox read-only "Write up the meeting in standup.txt. …"` (not ephemeral, so Codex keeps the session) | the agent reads `trail-pack/…/skills/trail-notes/SKILL.md` and writes up the transcript |
| 8. Import the use | `pack usage import-codex --hub howl --plugins …`, then `pack usage` | the read found in Codex's session files: `trail-notes 1 1 <today> 1` |

Each session's full log is kept in `$DEMO/ask.log` and `$DEMO/use.log`; the task prints only the
agent's last message, and keeps Codex's own add output (which names the user's home folder) out
of the terminal. Cleanup removes both plugins and the marketplace, and the empty
`plugins/cache/howl` folder Codex leaves behind.

A run from 2026-11-29, with another hub's `hub` router also installed in that Codex:

```text
== 4. add the hub to Codex
added marketplace howl and plugin howl-router@howl
== 5. session one - find a skill and install it
Installed `trail-pack` from Howl. Skill: `trail-notes`—meeting write-ups with decisions, owners, dates.

Available next Codex session.
== 6. session two - use it
Skill used: `trail-pack:trail-notes`

## Decisions
- Accept `first-howl` Tuesday after Ada's fix. Decision: Linus; Grace agreed.
- Retire old `howl-lint` script. Decision: Grace. Effective: this sprint.
[...]
## Actions
- Ada — fix `first-howl` onboarding links by Monday.
- Linus — review and accept `first-howl` Tuesday.
- Linus — remove old `howl-lint` script by 12th.
[...]
Removed plugin `trail-pack` from marketplace `howl`.
Removed plugin `howl-router` from marketplace `howl`.
Removed marketplace `howl`.
```

Its `ask.log` shows `pack route` answering `use trail-notes 0.460`; the agent passed the whole
request, install consent included, as the text to route.

## A recorded run

From 2026-11-29, Claude Code with another hub's router (a skill named `hub`, from a different marketplace) also enabled
for the user:

```text
== 1. submit, review
submitted: first-howl, den-lint, trail-notes
trail-notes: Accepted
den-lint: Accepted
first-howl: ChangesAsked
== 2. define the plugins
defined plugin trail-pack 0.1.0
defined plugin den-pack 0.1.0
defined plugin howl-guard 0.1.0
== 3. bundle, market, index
../dist/trail-pack: wrote 1 files
../dist/den-pack: wrote 3 files
../dist: wrote 11 files
indexed 2 entries in Prime
== 4. add the hub to Claude Code, this project only
✔ Successfully added marketplace: howl (declared in project settings)
✔ Successfully installed plugin: howl-router@howl (scope: project)
== 5. session one - find a skill and install it
Yes, the hub has a fit: `trail-notes` from the `trail-pack` plugin. [...]
- How I found it: ran `pack route ... --client claude-code --audience developers`,
  which returned `use trail-notes 0.543`.
- Install: ran `claude plugin install trail-pack@howl --scope project`, which printed
  `Successfully installed plugin: trail-pack@howl (scope: project)`.
== 6. session two - use it
Skill used: `trail-pack:trail-notes`. Source: `standup.txt:1-8`. No file edited.

Decisions
| Ship den-lint rules to Coding plugin | Ada proposed, Grace agreed | next week |
| Accept first-howl Tuesday, once Ada's fix is in | Linus proposed, Grace agreed | Tuesday |
| Drop old howl-lint script (unused) | Grace proposed, Linus took removal | by the 12th |
Actions
| Fix first-howl onboarding links | Ada | Monday |
| Review first-howl | Linus | Tuesday |
| Remove howl-lint script | Linus | the 12th |
Open questions
- Which Thursday was the meeting? [...]
✔ Successfully uninstalled plugin: trail-pack (scope: project)
✔ Successfully uninstalled plugin: howl-router (scope: project)
✔ Successfully removed marketplace: howl
```

The agent's wording differs from run to run; the router's score depends on how the agent
phrases the request it passes to `pack route` (0.543 here, 0.649 in an earlier run).

## What it does not show

- Claude Desktop Chat. It has no shell, so it chooses from the router's table by description;
  that path has not been run.
- A shared catalogue. The store is local to the demo project; a Core server works the same way
  (`--core`), and a hosted tenant is a later, optional step.
- How often the router wins against another hub's router. Since the skill took the hub's name
  it has won every run with that other router installed: two in Claude Code, one in Codex. It
  lost the one run made before the rename.
