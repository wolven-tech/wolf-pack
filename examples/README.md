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
`hub.json` names the marketplace and describes three plugins:

| Plugin | Contains | For |
|---|---|---|
| `trail-pack` | skills (bundled `trail-notes`) | everyone |
| `den-pack` | skills (bundled `den-lint` and its rules) | developers |
| `howl-guard` | a hook, written by hand | developers |

`pack market` writes everything else from it:

```console
$ pack market examples/howl-plugins
examples/howl-plugins: wrote 8 files
```

| Generated | What it holds |
|---|---|
| `.claude-plugin/marketplace.json` | all three plugins; `howl` is the heading Claude shows and the suffix in `den-pack@howl` |
| `.agents/plugins/marketplace.json` | `trail-pack` and `den-pack` only: Codex runs no hooks, so `howl-guard` is left out; the title Codex shows is "Howl Skills Hub" |
| `<plugin>/.claude-plugin/plugin.json` | display name, version, description, author, for each plugin |
| `<plugin>/plugin.json` | the Codex display fields, for the two Codex plugins |
| `INSTALL.md` | the install command per plugin and client, and the Codex sparse add listing exactly the Codex plugins |

Real clients read it the same way. `claude plugin validate --strict` passes; a scratch Claude
installs `den-pack@howl` and `howl-guard@howl`; a scratch Codex lists `trail-pack@howl` and
`den-pack@howl`, never `howl-guard`, and installs `den-pack`.

`pack market --check examples/howl-plugins` fails on a missing or stale generated file, and a test
runs it, with the bundle checks, on every `task check`.
