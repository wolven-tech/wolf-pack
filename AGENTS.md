# wolf-pack

A skill hub on AllSource: catalogue, routing, scoping and marketplaces for Claude and Codex, for
any source of skills. Read `docs/concepts/hub-capabilities.md` before changing behaviour; every
capability there is a requirement. Index: `docs/README.md`. Rules: `.claude/rules/`, loaded in
every session; which of them is enforced where: `docs/guides/repo-rules.md`.

| Path | What |
|---|---|
| `crates/wolf-pack/` | the `pack` CLI; domain, sources and marketplace code land here first and split into crates when a second consumer appears |
| `examples/` | fictional skill sources and what `pack` makes of them; tests read them |
| `docs/concepts/` | what the hub does and why |
| `docs/plans/` | designs; one per decision-sized change |
| `docs/guides/` | how to work in this repo |

## Commands

```bash
task hooks   # once per clone: pre-commit runs every check, pre-push refuses main
task check   # cargo fmt --check, clippy -D warnings, tests
task demo        # the hub end to end in Claude Code; needs a local Prime on :3905
task demo:codex  # the same in Codex; adds and removes a howl marketplace in the user's Codex
task prime       # local Prime on :3905, synced to the hosted tenant when .env names one
task tenant:check  # read the hosted tenant back (also tenant:seed, tenant:sync-usage); key in .env only
task screens:route   # re-record a README screenshot from a real run (also screens:claude,
                     # screens:codex); run after a change the README shows
```

## Git (CRITICAL)

- **Show `git diff --cached` and wait for approval before every commit.** An amend is a
  commit; `--stat` is not the diff; a green `task check` is not approval. The commit hook asks
  on every `git commit`.
- **Never push to `main`.** Every change goes through a PR. `.githooks/pre-push` refuses a push
  to `main` or `master` by the remote ref, and refuses a branch whose PR already merged.
- **Rebase merges only, linear history.** Squash and merge commits are disabled; the head branch
  is deleted on merge, so start the next change from a fresh branch off `origin/main`.
- **One PR = one commit per author.** Collapse your own work before review and push with
  `--force-with-lease`; amend for follow-ups. Never rewrite another author's commit.
  `.githooks/pre-push` refuses the push otherwise.

  ```bash
  git reset --soft "$(git merge-base origin/main HEAD)"
  git commit
  git push --force-with-lease
  ```

- **PR title:** `<type>(t-<id>): <summary>`, the chronis task as scope, e.g.
  `feat(t-762f25): entry and event types`. Type is one of feat fix refactor test docs chore.
  Open PRs with `task pr -- "<title>"`, which checks the title first. No task yet: create one
  (`cn task create ... --toon`).

## Rules

- Rust for all code. No Python or Node unless a library forces it.
- Fixtures and examples stay fictional: no company names, catalogue ids, page ids or internal
  URLs from any real hub.
- No secrets in any file; pre-commit refuses a staged private key.
- Track work in chronis (`cn ... --toon`); claim before starting, done when pushed.
- Generated files (marketplaces, plugin manifests, bundles) are never edited by hand; change the
  generator or the catalogue.
- No CI: GitHub Actions is off for this repo. Every check runs from the git hooks (`task hooks`
  once per clone); a new check joins `task check` or a hook, or it runs nowhere.
- Writing: no AI tells in anything a person reads (`.claude/rules/anti-slop.md`); comments carry
  only what the code cannot say (`.claude/rules/comments.md`).
- Deliverables are files under `docs/`, Markdown by default, each indexed in `docs/README.md`.
