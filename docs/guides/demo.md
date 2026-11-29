# The end-to-end demo

`task demo` builds a skill hub from nothing and uses it from a real agent: a skill source is
submitted and reviewed, plugins are defined and bundled, the marketplaces are generated, the
catalogue is indexed for routing, and then two Claude Code sessions run. The first asks the hub
for a skill and installs what the router picks; the second uses the installed skill.

## What it needs

- A Prime in HTTP mode on port 3905:
  `allsource-prime --mode http --data-dir ~/.prime/wolf-pack --port 3905`. The task checks
  `/health` first and stops with that command if nothing answers.
- `claude` on `PATH`, signed in. The sessions run with `claude -p` and only the tools they need:
  session one may run `pack route`, `git rev-parse` and `claude plugin install`; session two may
  only read files.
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

When the task ends, deferred steps uninstall both plugins and remove the `howl` marketplace.
Project scope keeps the plugins out of other projects, but Claude Code still records the
marketplace and the installs in the user's plugin files, so the cleanup matters.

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

- Codex and Claude Desktop Chat. The router has run in Codex (`pack route` picked `trail-notes`
  at 0.601 when the request named the router), but the install and use steps have not been run
  there, and Desktop Chat has no shell, so it chooses from the router's table by description.
- A shared catalogue. The store is local to the demo project; a Core server works the same way
  (`--core`), and a hosted tenant is a later, optional step.
- How often the router wins against another hub's router. It won in the two runs made with
  that other router enabled after the skill took the hub's name, and lost the one run made before.
