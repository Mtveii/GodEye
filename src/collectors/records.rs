use reqwest::Client;

use crate::{
    config::Config,
    models::{Finding, Seed},
    sources::SourceSpec,
};

use super::base;

const RU_SITES: &[(&str, &str)] = &[
    ("EGRUL", "egrul.nalog.ru"),
    ("Fedresurs", "fedresurs.ru"),
    ("FSSP", "fssp.gov.ru"),
    ("SudAct", "sudact.ru"),
    ("KAD Arbitr", "kad.arbitr.ru"),
    ("GAS Justice", "gaspravosudie.ru"),
    ("Rosreestr", "rosreestr.gov.ru"),
    ("RUPEP", "rupep.org"),
    ("Data gov RU", "data.gov.ru"),
    ("OpenSanctions", "opensanctions.org"),
];

const WORLD_SITES: &[(&str, &str)] = &[
    ("OpenCorporates", "opencorporates.com"),
    ("CourtListener", "courtlistener.com"),
    ("Justia", "justia.com"),
    ("SEC EDGAR", "sec.gov"),
    ("Google Patents", "patents.google.com"),
    ("ICIJ", "icij.org"),
    (
        "Companies House",
        "find-and-update.company-information.service.gov.uk",
    ),
];

pub async fn run(
    client: &Client,
    cfg: &Config,
    _sources: &[SourceSpec],
    seeds: &[Seed],
) -> Vec<Finding> {
    let names: Vec<Seed> = seeds.iter().filter(|s| s.kind == "name").cloned().collect();
    let mut out = base::dork_sites(client, cfg, &names, RU_SITES, "records_ru").await;
    out.extend(base::dork_sites(client, cfg, &names, WORLD_SITES, "records_world").await);
    out
}
