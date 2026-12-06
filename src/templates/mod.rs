pub mod env;
mod fetch;
pub mod host;
pub mod service;

pub(crate) const REPO: &str = "https://github.com/elliot14A/rocky.git";
pub(crate) const REPO_REV: &str = "100e887fa88bfce00bd99c3234bbc6ef25ed47ba";

pub use fetch::{fetch_partitions, fetch_provider, fetch_template};
