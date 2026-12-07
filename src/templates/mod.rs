pub mod env;
mod fetch;
pub mod host;
pub mod service;

pub use fetch::{fetch_partitions, fetch_provider, fetch_template};
