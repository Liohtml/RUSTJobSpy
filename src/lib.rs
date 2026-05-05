pub mod browser;
pub mod error;
pub mod model;
pub mod scraper_trait;
pub mod scrapers;
pub mod util;

use error::{JobSpyError, Result};
use model::{Country, DescriptionFormat, JobPost, JobType, Site};
use scraper_trait::ScraperInput;
use scrapers::create_scraper;
use util::convert_to_annual;

use tracing::{info, warn};

/// Configuration for the `scrape_jobs` orchestrator.
pub struct ScrapeConfig {
    pub site_names: Vec<Site>,
    pub search_term: String,
    pub location: Option<String>,
    pub country: Country,
    pub distance: u32,
    pub is_remote: bool,
    pub job_type: Option<JobType>,
    pub easy_apply: bool,
    pub description_format: DescriptionFormat,
    pub results_wanted: u32,
    pub hours_old: Option<u32>,
    pub proxies: Vec<String>,
    pub enforce_annual_salary: bool,
    pub linkedin_fetch_description: bool,
    pub verbose: u8,
}

impl Default for ScrapeConfig {
    fn default() -> Self {
        Self {
            site_names: vec![Site::Indeed],
            search_term: String::new(),
            location: None,
            country: Country::USA,
            distance: 50,
            is_remote: false,
            job_type: None,
            easy_apply: false,
            description_format: DescriptionFormat::Markdown,
            results_wanted: 15,
            hours_old: None,
            proxies: Vec::new(),
            enforce_annual_salary: false,
            linkedin_fetch_description: false,
            verbose: 1,
        }
    }
}

/// Initialize tracing/logging based on verbosity level.
fn init_logging(verbose: u8) {
    use tracing_subscriber::EnvFilter;

    let filter = match verbose {
        0 => "warn",
        1 => "info",
        2 => "debug",
        _ => "trace",
    };

    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter)),
        )
        .try_init();
}

/// Main orchestrator: scrape jobs from one or more sites concurrently.
pub async fn scrape_jobs(config: ScrapeConfig) -> Result<Vec<JobPost>> {
    // 1. Validate
    if config.search_term.trim().is_empty() {
        return Err(JobSpyError::InvalidInput(
            "search_term must not be empty".to_string(),
        ));
    }

    // 2. Init logging
    init_logging(config.verbose);

    info!(
        "Starting scrape for '{}' across {} site(s)",
        config.search_term,
        config.site_names.len()
    );

    // 3. Spawn a task per site
    let mut handles = Vec::new();

    for site in &config.site_names {
        let scraper = create_scraper(site.clone(), config.proxies.clone());

        let input = ScraperInput {
            site_type: vec![site.clone()],
            search_term: Some(config.search_term.clone()),
            location: config.location.clone(),
            country: Some(config.country.clone()),
            distance: config.distance,
            is_remote: config.is_remote,
            job_type: config.job_type.clone(),
            easy_apply: if config.easy_apply {
                Some(true)
            } else {
                None
            },
            description_format: config.description_format.clone(),
            results_wanted: config.results_wanted,
            hours_old: config.hours_old,
            linkedin_fetch_description: config.linkedin_fetch_description,
            ..ScraperInput::default()
        };

        let site_name = site.clone();
        let handle = tokio::spawn(async move {
            let result = scraper.scrape(&input).await;
            (site_name, result)
        });

        handles.push(handle);
    }

    // 4. Collect results
    let mut all_jobs: Vec<JobPost> = Vec::new();

    for handle in handles {
        match handle.await {
            Ok((site, Ok(response))) => {
                info!("Site {:?}: got {} jobs", site, response.jobs.len());
                all_jobs.extend(response.jobs);
            }
            Ok((site, Err(e))) => {
                warn!("Site {:?} failed: {}", site, e);
            }
            Err(e) => {
                warn!("Task join error: {}", e);
            }
        }
    }

    // 5. Enforce annual salary conversion
    if config.enforce_annual_salary {
        for job in &mut all_jobs {
            if let Some(ref comp) = job.compensation {
                job.compensation = Some(convert_to_annual(comp));
            }
        }
    }

    // 6. Sort by date_posted desc, then by site name
    all_jobs.sort_by(|a, b| {
        b.date_posted
            .cmp(&a.date_posted)
            .then_with(|| format!("{:?}", a.site).cmp(&format!("{:?}", b.site)))
    });

    info!("Total jobs collected: {}", all_jobs.len());

    Ok(all_jobs)
}
