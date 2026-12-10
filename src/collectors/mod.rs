use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

pub mod base;
pub mod email;
pub mod image;
pub mod infra;
pub mod leaks;
pub mod phone;
pub mod records;
pub mod registry;
pub mod search;
pub mod social;
pub mod telegram;
pub mod username;

pub async fn dispatch(
    name: &str,
    client: &Client,
    cfg: &Config,
    sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    match name {
        "username" => username::run(client, cfg, sources, seeds).await,
        "search" => search::run(client, cfg, sources, seeds).await,
        "phone" => phone::run(client, cfg, sources, seeds).await,
        "email" => email::run(client, cfg, sources, seeds).await,
        "telegram" => telegram::run(client, cfg, sources, seeds).await,
        "social" => social::run(client, cfg, sources, seeds).await,
        "records" => records::run(client, cfg, sources, seeds).await,
        "image" => image::run(client, cfg, sources, seeds).await,
        "leaks" => leaks::run(client, cfg, sources, seeds).await,
        "infra" => infra::run(client, cfg, sources, seeds).await,
        _ => Vec::new(),
    }
}
