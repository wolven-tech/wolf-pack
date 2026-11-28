---
name: den-lint
description: Sets up workspace lints for a Rust repository and fixes what they report. Use when asked to "add clippy", "tighten the lints" or "why is CI red on clippy".
audience: developers
works-with: claude-code, codex
requires: cargo
tags: rust, code style
---

# den-lint

1. Add a `[workspace.lints]` table: forbid `unsafe_code`, warn on `clippy::pedantic`.
2. Run `cargo clippy --workspace --all-targets -- -D warnings` and fix each finding at its cause.
3. Allow a lint only with a one-line reason next to it, as
   [the allowance rule](../../rules/lint-allowances.md) says.
