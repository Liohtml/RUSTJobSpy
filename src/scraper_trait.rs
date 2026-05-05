use async_trait::async_trait;

use crate::error::Result;
use crate::model::{Country, DescriptionFormat, JobPost, JobType, Site};

#[derive(Debug, Clone)]
pub struct ScraperInput {
    pub site_type: Vec<Site>,
    pub search_term: Option<String>,
    pub location: Option<String>,
    pub country: Option<Country>,
    pub distance: u32,
    pub is_remote: bool,
    pub job_type: Option<JobType>,
    pub easy_apply: Option<bool>,
    pub description_format: DescriptionFormat,
    pub results_wanted: u32,
    pub hours_old: Option<u32>,
    pub request_timeout: u64,
    pub linkedin_fetch_description: bool,
    pub linkedin_company_ids: Option<Vec<u64>>,
}

impl Default for ScraperInput {
    fn default() -> Self {
        Self {
            site_type: vec![Site::default()],
            search_term: None,
            location: None,
            country: None,
            distance: 50,
            is_remote: false,
            job_type: None,
            easy_apply: None,
            description_format: DescriptionFormat::default(),
            results_wanted: 15,
            hours_old: None,
            request_timeout: 10,
            linkedin_fetch_description: false,
            linkedin_company_ids: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct JobResponse {
    pub jobs: Vec<JobPost>,
}

#[async_trait]
pub trait Scraper: Send + Sync {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse>;
}
