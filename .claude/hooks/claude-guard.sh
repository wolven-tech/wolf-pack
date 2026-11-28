#!/usr/bin/env bash
# Runs a claude-guard subcommand when the binary is on this machine; it is per
# machine, never vendored. Without it, infra-guard asks on every Bash call rather
# than letting a prod mutation through unchecked; the other guards allow and say so.
# A user-level registration of the same subcommand already runs it, and Claude
# Code only dedupes identical command strings.
if grep -qs "claude-guard $1\"" "$HOME/.claude/settings.json"; then
  exit 0
fi
bin=$(command -v claude-guard || echo "$HOME/.cargo/bin/claude-guard")
if [ -x "$bin" ]; then
  # A build older than the subcommand prints usage and exits 2, which PreToolUse
  # reads as a block on every call. Its usage line names what it has.
  case $("$bin" </dev/null 2>&1) in
  *"$1"*) exec "$bin" "$@" ;;
  esac
  echo "claude-guard at $bin predates '$1': hook inactive" >&2
  exit 0
fi
if [ "$1" = "infra-guard" ]; then
  cat <<'JSON'
{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"claude-guard is not installed, so infra-guard cannot check this command for prod mutations."}}
JSON
  exit 0
fi
echo "claude-guard not installed: '$1' hook inactive" >&2
exit 0
