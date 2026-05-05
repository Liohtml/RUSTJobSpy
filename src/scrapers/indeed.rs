use async_trait::async_trait;
use chrono::NaiveDate;
use reqwest::Client;
use serde_json::{json, Value};
use std::collections::HashSet;
use tracing::warn;

use crate::error::{JobSpyError, Result};
use crate::model::{
    Compensation, CompensationInterval, Country, DescriptionFormat, JobPost, JobType, Location,
    Site,
};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

const GRAPHQL_URL: &str = "https://apis.indeed.com/graphql";

pub struct IndeedScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl IndeedScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn job_type_code(jt: &JobType) -> Option<&'static str> {
        match jt {
            JobType::FullTime => Some("CF3CP"),
            JobType::PartTime => Some("75GKK"),
            JobType::Contract => Some("NJXCK"),
            JobType::Temporary => Some("MISAB"),
            JobType::Internship => Some("VDTG7"),
            _ => None,
        }
    }

    fn build_query(
        &self,
        input: &ScraperInput,
        cursor: Option<&str>,
    ) -> Value {
        let what = input.search_term.clone().unwrap_or_default();
        let location = input.location.clone().unwrap_or_default();

        let mut filters = Vec::new();

        // Job type filter
        if let Some(ref jt) = input.job_type {
            if let Some(code) = Self::job_type_code(jt) {
                filters.push(json!({
                    "field": "jobType",
                    "values": [code]
                }));
            }
        }

        // Remote filter
        if input.is_remote {
            filters.push(json!({
                "field": "remotejob",
                "values": ["REMOTE"]
            }));
        }

        // Easy apply filter
        if input.easy_apply == Some(true) {
            filters.push(json!({
                "field": "iaFlag",
                "values": ["true"]
            }));
        }

        // Hours old / date filter
        if let Some(hours) = input.hours_old {
            let days = (hours / 24).max(1);
            filters.push(json!({
                "field": "datePosted",
                "values": [format!("{}", days)]
            }));
        }

        let mut variables: Value = json!({
            "what": what,
            "location": {
                "where": location,
                "radius": input.distance
            },
            "limit": 20,
            "sort": "DATE",
            "filters": filters
        });

        if let Some(c) = cursor {
            variables["cursor"] = json!(c);
        }

        json!({
            "query": "query GetJobSearch($what: String, $location: LocationInput, $limit: Int, $cursor: String, $sort: SortInput, $filters: [FilterInput]) { jobSearch(what: $what, location: $location, limit: $limit, cursor: $cursor, sort: $sort, filters: $filters) { results { job { key title description { html } datePublished company { name companyReviewModel { ratingsModel { rating count } } } compensation { baseSalary { range { min max } unitText } currencyCode } location { city state country formatted } sourceId externalApplyUrl } } pageInfo { nextCursor } } }",
            "variables": variables
        })
    }

    fn format_description(&self, html: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => html.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(html),
            DescriptionFormat::Plain => html_to_plain(html),
        }
    }

    fn parse_compensation(&self, comp_val: &Value) -> Option<Compensation> {
        let base = comp_val.get("baseSalary")?;
        let range = base.get("range")?;
        let min = range.get("min").and_then(|v| v.as_f64());
        let max = range.get("max").and_then(|v| v.as_f64());

        if min.is_none() && max.is_none() {
            return None;
        }

        let unit = base
            .get("unitText")
            .and_then(|v| v.as_str())
            .unwrap_or("YEAR");
        let interval = match unit.to_uppercase().as_str() {
            "HOUR" => CompensationInterval::Hourly,
            "DAY" => CompensationInterval::Daily,
            "WEEK" => CompensationInterval::Weekly,
            "MONTH" => CompensationInterval::Monthly,
            _ => CompensationInterval::Yearly,
        };

        let currency = comp_val
            .get("currencyCode")
            .and_then(|v| v.as_str())
            .unwrap_or("USD")
            .to_string();

        Some(Compensation {
            interval: Some(interval),
            min_amount: min,
            max_amount: max,
            currency: Some(currency),
        })
    }

    fn parse_job(&self, result: &Value, input: &ScraperInput, domain: &str) -> Option<JobPost> {
        let job = result.get("job")?;

        let key = job.get("key").and_then(|v| v.as_str())?;
        let title = job.get("title").and_then(|v| v.as_str()).map(String::from);
        let company_name = job
            .get("company")
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .map(String::from);

        let description_html = job
            .get("description")
            .and_then(|d| d.get("html"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let description = if description_html.is_empty() {
            None
        } else {
            Some(self.format_description(description_html, &input.description_format))
        };

        let emails = description
            .as_deref()
            .map(extract_emails)
            .unwrap_or_default();

        let job_type = description
            .as_deref()
            .map(extract_job_type)
            .unwrap_or_default();

        let loc = job.get("location");
        let location = loc.map(|l| Location {
            city: l.get("city").and_then(|v| v.as_str()).map(String::from),
            state: l.get("state").and_then(|v| v.as_str()).map(String::from),
            country: input.country.clone(),
        });

        let compensation = job.get("compensation").and_then(|c| self.parse_compensation(c));

        let date_posted = job
            .get("datePublished")
            .and_then(|v| v.as_str())
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());

        let job_url = Some(format!("https://{}.indeed.com/viewjob?jk={}", domain, key));

        let job_url_direct = job
            .get("externalApplyUrl")
            .and_then(|v| v.as_str())
            .map(String::from);

        let (company_rating, company_reviews_count) = job
            .get("company")
            .and_then(|c| c.get("companyReviewModel"))
            .and_then(|r| r.get("ratingsModel"))
            .map(|rm| {
                let rating = rm.get("rating").and_then(|v| v.as_f64());
                let count = rm.get("count").and_then(|v| v.as_u64());
                (rating, count)
            })
            .unwrap_or((None, None));

        Some(JobPost {
            id: Some(key.to_string()),
            site: Site::Indeed,
            job_url,
            job_url_direct,
            title,
            company_name,
            location,
            description,
            job_type,
            compensation,
            date_posted,
            emails,
            is_remote: input.is_remote,
            company_rating,
            company_reviews_count,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for IndeedScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let country = input.country.as_ref().unwrap_or(&Country::USA);
        let domain = country.indeed_domain();

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut cursor: Option<String> = None;

        loop {
            if jobs.len() >= input.results_wanted as usize {
                break;
            }

            let query = self.build_query(input, cursor.as_deref());

            let resp = self
                .client
                .post(GRAPHQL_URL)
                .header("Content-Type", "application/json")
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                )
                .json(&query)
                .send()
                .await
                .map_err(|e| JobSpyError::Indeed(format!("HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                return Err(JobSpyError::Indeed(format!(
                    "HTTP {} from Indeed API",
                    resp.status()
                )));
            }

            let body: Value = resp
                .json()
                .await
                .map_err(|e| JobSpyError::Indeed(format!("Failed to parse response: {}", e)))?;

            let search = match body
                .get("data")
                .and_then(|d| d.get("jobSearch"))
            {
                Some(s) => s,
                None => {
                    warn!("No jobSearch in Indeed response");
                    break;
                }
            };

            let results = match search.get("results").and_then(|r| r.as_array()) {
                Some(r) => r,
                None => break,
            };

            if results.is_empty() {
                break;
            }

            for result in results {
                if jobs.len() >= input.results_wanted as usize {
                    break;
                }

                if let Some(job) = self.parse_job(result, input, domain) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    }
                }
            }

            // Get next cursor
            cursor = search
                .get("pageInfo")
                .and_then(|pi| pi.get("nextCursor"))
                .and_then(|v| v.as_str())
                .map(String::from);

            if cursor.is_none() {
                break;
            }
        }

        Ok(JobResponse { jobs })
    }
}
