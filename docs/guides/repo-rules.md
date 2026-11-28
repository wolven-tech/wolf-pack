# Repo rules and what enforces them

This repository runs no CI: GitHub Actions is turned off for it, and branch protection is not
available on its plan ("Upgrade to GitHub Pro or make this repository public to enable this
feature"). The blocking layers are the merge-method setting, the local git hooks and the agent
hooks. Set up a clone once with `task hooks`, and never bypass a hook (`--no-verify` or a skip
variable): nothing runs behind it.

| Rule | Enforced by | Blocks? |
|---|---|---|
| rebase merges only, branch deleted on merge | repository settings (squash and merge commits disabled) | yes: the merge button offers nothing else |
| no private key in a commit | `.githooks/pre-commit` | yes, locally |
| fmt, clippy, tests pass before a commit | `.githooks/pre-commit` runs `task check` under a 300 s timeout | yes, locally |
| never push to `main` or `master` | `.githooks/pre-push`, by the remote ref | yes, locally |
| never push a branch whose PR merged | `.githooks/pre-push` (`gh pr list --state merged`) | yes, locally; fails open without `gh` |
| one commit per author per PR | `.githooks/pre-push` counts authors since `origin/main` | yes, locally |
| PR title `<type>(t-<id>): <summary>` | `task pr` runs `.githooks/check-pr-title` before `gh pr create` | yes, when the PR is opened with `task pr` |
| review the staged diff before every commit | `.claude/hooks/commit-hook.sh` asks on every `git commit` | yes, for agents |
| agent Bash hygiene, prod commands, PR count, comment hygiene | `.claude/hooks/claude-guard.sh` (bash-hygiene, infra-guard, pr-guard, comment-hygiene) | when `claude-guard` is installed |
| everything in `.claude/rules/` | loaded into every agent session | by the agent |

A PR opened in the GitHub UI skips the title check; open PRs with `task pr`.
