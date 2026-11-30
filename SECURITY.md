# Security

## Reporting a vulnerability

Report privately through GitHub's [private vulnerability
reporting](https://github.com/wolven-tech/wolf-pack/security/advisories/new), not in a public
issue. Say what you did, what happened, and what you think an attacker gets from it. A proof of
concept helps and is not required.

## What is in scope

A hub decides what code runs inside other people's agents, so the parts most worth looking at are
the ones that choose or ship that code:

- **The review gate.** Only entries with an `accepted` verdict reach the catalogue, the router or
  a marketplace (`crates/wolf-pack/src/catalogue.rs`). A path that offers a submitted or
  changes-asked entry is a bug.
- **Client and audience scoping.** `Entry::offered` keeps hooks and output styles out of clients
  that cannot run them and keeps an entry to its audience. The router filters on it after Prime
  returns its matches (`crates/wolf-pack/src/router.rs`).
- **The bundler.** `pack bundle` copies a skill and every file it links to into a plugin. A link
  that escapes the source, or reaches another skill, must be refused
  (`crates/wolf-pack/src/bundle.rs`).
- **The tenant boundary.** Core answers a query with no `tenant_id` with HTTP 200 and an empty
  result. `HttpStore` names the tenant on every call (`crates/wolf-pack/src/store.rs`).
- **Generated marketplaces.** `pack market` owns the router plugin folder whole and `--check`
  fails on any file it did not generate.

## Known limitations

- **No authentication on the local services.** The demo talks to a local Prime and an embedded
  store with no credentials.
- **The hosted key lives in a local `.env`.** `ALLSOURCE_API_KEY` sits in the repository root's
  `.env`, which `.gitignore` excludes; keep it mode 600. `pack` reads it from the environment and
  sends it as `Authorization: Bearer`; it never takes the key as a flag, so it does not show in a
  process listing. Prime gets it as `PRIME_API_KEY` from `task prime`.
- **The router is advisory.** `pack route` picks an entry and the agent follows the router skill.
  Installing a plugin still goes through the client's own install command and its prompts.
- **No CI.** The checks run from the local git hooks (`docs/guides/repo-rules.md`); a clone
  without `task hooks` runs none of them.
