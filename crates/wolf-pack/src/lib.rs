//! wolf-pack: a skill hub for any source of skills, catalogued in `AllSource`.
//! Design: `docs/plans/2026-11-28-allsource-hub-design.md`.

pub mod bundle;
pub mod catalogue;
pub mod client;
pub mod events;
pub mod hygiene;
pub mod market;
pub mod mcp;
pub mod prime;
pub mod router;
pub mod source_git;
pub mod store;
pub mod usage;

#[cfg(test)]
mod bundle_tests;

#[cfg(test)]
mod catalogue_tests;

#[cfg(test)]
mod client_tests;

#[cfg(test)]
mod events_tests;

#[cfg(test)]
mod hygiene_tests;

#[cfg(test)]
mod market_tests;

#[cfg(test)]
mod mcp_tests;

#[cfg(test)]
mod router_tests;

#[cfg(test)]
mod source_git_tests;

#[cfg(test)]
mod usage_tests;
