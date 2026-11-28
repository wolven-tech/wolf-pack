#!/bin/bash
# PreToolUse on Bash: every git commit asks the user first, so the staged diff is
# reviewed before it becomes a commit, and Co-Authored-By: Claude trailers are
# stripped from the message.

INPUT=$(cat)

# git, optionally with -C <dir> / -c <key=val>, then the commit subcommand.
COMMIT_RE='(^|[[:space:];&|(])git([[:space:]]+-[Cc][[:space:]]+[^[:space:]]+)*[[:space:]]+commit([[:space:]]|$)'

# Without jq the command cannot be parsed or rewritten; ask rather than let a
# commit through unreviewed.
if ! command -v jq >/dev/null; then
  if echo "$INPUT" | grep -qE 'git.*commit'; then
    echo '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"commit-hook needs jq to strip trailers; review the message by hand"}}'
  fi
  exit 0
fi

COMMAND=$(echo "$INPUT" | jq -r '.tool_input.command // empty')

if ! echo "$COMMAND" | grep -qE "$COMMIT_RE"; then
  exit 0
fi

# Drop a trailer passed as its own -m argument, then any message line that is only
# the trailer. A whole-line delete on the raw command would drop a one-line commit.
CLEANED=$(echo "$COMMAND" |
  sed -E 's/[[:space:]]+-m[[:space:]]+"Co-Authored-By:[^"]*[Cc]laude[^"]*"//g' |
  sed -E "s/[[:space:]]+-m[[:space:]]+'Co-Authored-By:[^']*[Cc]laude[^']*'//g" |
  sed -E '/^[[:space:]]*Co-Authored-By:.*[Cc]laude/d' |
  sed -E '/^[[:space:]]*$/{ N; /^\n[[:space:]]*$/d; }')

if [ -z "$CLEANED" ]; then
  CLEANED="$COMMAND"
fi

jq -n --arg cmd "$CLEANED" '{
  hookSpecificOutput: {
    hookEventName: "PreToolUse",
    permissionDecision: "ask",
    updatedInput: { command: $cmd }
  }
}'
