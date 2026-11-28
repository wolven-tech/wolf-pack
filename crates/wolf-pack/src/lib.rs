//! wolf-pack: a skill hub for any source of skills, catalogued in `AllSource`.
//! Design: `docs/plans/2026-11-28-allsource-hub-design.md`.

pub mod bundle;
pub mod catalogue;
pub mod client;
pub mod market;
pub mod source_git;

#[cfg(test)]
mod bundle_tests;

#[cfg(test)]
mod catalogue_tests;

#[cfg(test)]
mod client_tests;

#[cfg(test)]
mod market_tests;

#[cfg(test)]
mod source_git_tests;
