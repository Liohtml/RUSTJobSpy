use async_trait::async_trait;
use chrono::NaiveDate;
use rquest::Client;
use rquest_util::Emulation;
use serde_json::Value;
use std::collections::HashSet;
use tracing::warn;

use crate::error::{JobSpyError, Result};
use crate::model::{
    Compensation, CompensationInterval, DescriptionFormat, JobPost, Location, Site,
};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

const API_URL: &str = "https://www.ziprecruiter.com/jobs-search";

pub struct ZipRecruiterScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl ZipRecruiterScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Firefox136)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn build_params(&self, input: &ScraperInput, page: u32) -> Vec<(String, String)> {
        let mut params = Vec::new();

        if let Some(ref term) = input.search_term {
            params.push(("search".to_string(), term.clone()));
        }

        params.push(("page".to_string(), page.to_string()));
        params.push(("num_per_page".to_string(), "20".to_string()));

        if let Some(ref loc) = input.location {
            params.push(("location".to_string(), loc.clone()));
        }

        if input.distance > 0 {
            params.push(("radius".to_string(), input.distance.to_string()));
        }

        if let Some(hours) = input.hours_old {
            let days = (hours / 24).max(1);
            params.push(("days_ago".to_string(), days.to_string()));
        }

        if input.is_remote {
            params.push(("remote".to_string(), "1".to_string()));
        }

        params
    }

    fn format_description(&self, text: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => text.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(text),
            DescriptionFormat::Plain => html_to_plain(text),
        }
    }

    fn parse_interval(s: &str) -> CompensationInterval {
        match s.to_lowercase().as_str() {
            "hourly" | "hour" => CompensationInterval::Hourly,
            "daily" | "day" => CompensationInterval::Daily,
            "weekly" | "week" => CompensationInterval::Weekly,
            "monthly" | "month" => CompensationInterval::Monthly,
            _ => CompensationInterval::Yearly,
        }
    }

    fn parse_job(&self, job_val: &Value, input: &ScraperInput) -> Option<JobPost> {
        let id = job_val
            .get("id")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let title = job_val
            .get("name")
            .and_then(|v| v.as_str())
            .map(String::from);

        let company_name = job_val
            .get("hiring_company")
            .and_then(|c| c.get("name"))
            .and_then(|v| v.as_str())
            .map(String::from);

        let job_url = job_val
            .get("url")
            .and_then(|v| v.as_str())
            .map(String::from);

        let snippet = job_val
            .get("snippet")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let description = if snippet.is_empty() {
            None
        } else {
            Some(self.format_description(snippet, &input.description_format))
        };

        let emails = description
            .as_deref()
            .map(extract_emails)
            .unwrap_or_default();

        let job_type = description
            .as_deref()
            .map(extract_job_type)
            .unwrap_or_default();

        let city = job_val
            .get("city")
            .and_then(|v| v.as_str())
            .map(String::from);
        let state = job_val
            .get("state")
            .and_then(|v| v.as_str())
            .map(String::from);

        let location = if city.is_some() || state.is_some() {
            Some(Location {
                city,
                state,
                country: input.country.clone(),
            })
        } else {
            None
        };

        let salary_min = job_val.get("salary_min").and_then(|v| v.as_f64());
        let salary_max = job_val.get("salary_max").and_then(|v| v.as_f64());
        let salary_interval = job_val
            .get("salary_interval")
            .and_then(|v| v.as_str())
            .unwrap_or("yearly");

        let compensation = if salary_min.is_some() || salary_max.is_some() {
            Some(Compensation {
                interval: Some(Self::parse_interval(salary_interval)),
                min_amount: salary_min,
                max_amount: salary_max,
                currency: Some("USD".to_string()),
            })
        } else {
            None
        };

        let date_posted = job_val
            .get("posted_time")
            .and_then(|v| v.as_str())
            .and_then(|s| {
                // Try ISO format first, then common date formats
                NaiveDate::parse_from_str(s, "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(&s[..10], "%Y-%m-%d"))
                    .ok()
            });

        Some(JobPost {
            id,
            site: Site::ZipRecruiter,
            job_url,
            title,
            company_name,
            location,
            description,
            job_type,
            compensation,
            date_posted,
            emails,
            is_remote: input.is_remote,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for ZipRecruiterScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let mut all_jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if all_jobs.len() >= input.results_wanted as usize {
                break;
            }

            let params = self.build_params(input, page);

            let resp = self
                .client
                .get(API_URL)
                .header(
                    "User-Agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                )
                .header("Accept", "application/json")
                .query(&params)
                .send()
                .await
                .map_err(|e| {
                    JobSpyError::ZipRecruiter(format!("HTTP request failed: {}", e))
                })?;

            if !resp.status().is_success() {
                warn!("ZipRecruiter returned HTTP {}", resp.status());
                break;
            }

            let body: Value = resp
                .json()
                .await
                .map_err(|e| {
                    JobSpyError::ZipRecruiter(format!("Failed to parse response: {}", e))
                })?;

            let job_list = match body.get("jobs").and_then(|j| j.as_array()) {
                Some(j) if !j.is_empty() => j,
                _ => break,
            };

            for job_val in job_list {
                if all_jobs.len() >= input.results_wanted as usize {
                    break;
                }

                if let Some(job) = self.parse_job(job_val, input) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            all_jobs.push(job);
                        }
                    } else {
                        // No ID, just add it
                        all_jobs.push(job);
                    }
                }
            }

            page += 1;
        }

        Ok(JobResponse { jobs: all_jobs })
    }
}
