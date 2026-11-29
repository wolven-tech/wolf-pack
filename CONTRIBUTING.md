# Contributing

## Set up

```bash
task hooks   # once per clone: pre-commit runs task check, pre-push refuses main
task check   # cargo fmt --check, clippy -D warnings, tests
task demo        # the whole hub end to end in Claude Code; needs a local Prime and a signed-in claude
task demo:codex  # the same in Codex; needs a signed-in codex
```

The toolchain is pinned in `rust-toolchain.toml`.

## Rules

| Rule | Enforced by |
|---|---|
| fmt, clippy `-D warnings` and every test pass before a commit | `.githooks/pre-commit` |
| no push to `main`, no push to a branch whose PR merged | `.githooks/pre-push` |
| one commit per author per PR, rebase-merged | `.githooks/pre-push` and the repository's merge settings |
| PR title `<type>(t-<id>): <summary>` | `task pr` |
| fixtures and examples stay fictional | review |
| generated files are never edited by hand | `pack market --check` and `pack bundle --check`, run by the tests |

The full table, and what each layer can and cannot block, is in
[docs/guides/repo-rules.md](docs/guides/repo-rules.md). Agents working here also follow
[AGENTS.md](AGENTS.md) and the rules in `.claude/rules/`.

## Making a change

1. Track it in chronis: `cn task create "<title>" --toon`, then `cn claim <id> --toon`.
2. Branch from `origin/main`, change, and keep the branch at one commit.
3. Open the PR with `task pr -- "<type>(t-<id>): <summary>"`.
4. A user-visible change gets a run of `task demo` or a line in the PR's test plan saying why
   not.
