#!/usr/bin/env sh
# Example hook: asks before a git push that names main or master.
command=$(jq -r '.tool_input.command // empty')
case "$command" in
  *"git push"*main* | *"git push"*master*)
    echo '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"push to a protected branch"}}'
    ;;
esac
exit 0
