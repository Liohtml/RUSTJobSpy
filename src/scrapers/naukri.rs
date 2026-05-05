use async_trait::async_trait;
use chrono::NaiveDate;
use reqwest::Client;
use serde_json::Value;
use std::collections::HashSet;
use tracing::warn;

use crate::error::{JobSpyError, Result};
use crate::model::{
    Compensation, CompensationInterval, Country, DescriptionFormat, JobPost, JobType, Location,
    Site,
};
use crate::scraper_trait::{JobResponse, Scraper, ScraperInput};
use crate::util::{extract_emails, extract_job_type, html_to_markdown, html_to_plain};

const API_URL: &str = "https://www.naukri.com/jobapi/v3/search";

pub struct NaukriScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl NaukriScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn job_type_param(jt: &JobType) -> Option<&'static str> {
        match jt {
            JobType::FullTime => Some("fulltime"),
            JobType::PartTime => Some("parttime"),
            JobType::Contract => Some("contract"),
            JobType::Temporary => Some("temporary"),
            JobType::Internship => Some("internship"),
            _ => None,
        }
    }

    fn build_params(&self, input: &ScraperInput, page: u32) -> Vec<(String, String)> {
        let mut params = vec![
            ("noOfResults".to_string(), "20".to_string()),
            ("urlType".to_string(), "search_by_keyword".to_string()),
            ("searchType".to_string(), "adv".to_string()),
            ("pageNo".to_string(), page.to_string()),
        ];

        if let Some(ref term) = input.search_term {
            params.push(("keyword".to_string(), term.clone()));
        }

        if let Some(ref loc) = input.location {
            params.push(("location".to_string(), loc.clone()));
        }

        if input.is_remote {
            params.push(("wfhType".to_string(), "2".to_string()));
        }

        if let Some(ref jt) = input.job_type {
            if let Some(param) = Self::job_type_param(jt) {
                params.push(("jobType".to_string(), param.to_string()));
            }
        }

        params
    }

    fn format_description(&self, html: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => html.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(html),
            DescriptionFormat::Plain => html_to_plain(html),
        }
    }

    fn parse_salary(placeholder_label: &str) -> Option<Compensation> {
        // Naukri salary format: "3-5 Lacs PA" or "Not disclosed"
        let label = placeholder_label.trim();
        if label.is_empty()
            || label.to_lowercase().contains("not disclosed")
            || label.to_lowercase().contains("not mentioned")
        {
            return None;
        }

        // Try to parse "X-Y Lacs PA" or "X-Y Lakhs PA"
        let parts: Vec<&str> = label.split_whitespace().collect();
        if parts.len() >= 2 {
            let range_str = parts[0];
            let range_parts: Vec<&str> = range_str.split('-').collect();
            if range_parts.len() == 2 {
                let min = range_parts[0].parse::<f64>().ok();
                let max = range_parts[1].parse::<f64>().ok();

                // Convert Lacs to actual amount
                let multiplier =
                    if label.to_lowercase().contains("lac") || label.to_lowercase().contains("lakh")
                    {
                        100_000.0
                    } else if label.to_lowercase().contains("cr") {
                        10_000_000.0
                    } else {
                        1.0
                    };

                if min.is_some() || max.is_some() {
                    return Some(Compensation {
                        interval: Some(CompensationInterval::Yearly),
                        min_amount: min.map(|v| v * multiplier),
                        max_amount: max.map(|v| v * multiplier),
                        currency: Some("INR".to_string()),
                    });
                }
            }
        }

        None
    }

    fn parse_job(&self, detail: &Value, input: &ScraperInput) -> Option<JobPost> {
        let job_id = detail
            .get("jobId")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let title = detail
            .get("title")
            .and_then(|v| v.as_str())
            .map(String::from);

        let company_name = detail
            .get("companyName")
            .and_then(|v| v.as_str())
            .map(String::from);

        let job_url = detail
            .get("jdURL")
            .and_then(|v| v.as_str())
            .map(|u| {
                if u.starts_with("http") {
                    u.to_string()
                } else {
                    format!("https://www.naukri.com{}", u)
                }
            });

        let desc_html = detail
            .get("jobDescription")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let description = if desc_html.is_empty() {
            None
        } else {
            Some(self.format_description(desc_html, &input.description_format))
        };

        let emails = description
            .as_deref()
            .map(extract_emails)
            .unwrap_or_default();

        let job_type_from_desc = description
            .as_deref()
            .map(extract_job_type)
            .unwrap_or_default();

        // Parse placeholders for location and salary
        let mut location_str: Option<String> = None;
        let mut compensation: Option<Compensation> = None;

        if let Some(placeholders) = detail.get("placeholders").and_then(|p| p.as_array()) {
            for ph in placeholders {
                let ph_type = ph.get("type").and_then(|v| v.as_str()).unwrap_or("");
                let label = ph
                    .get("label")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");

                match ph_type {
                    "location" => {
                        location_str = Some(label.to_string());
                    }
                    "salary" => {
                        compensation = Self::parse_salary(label);
                    }
                    _ => {}
                }
            }
        }

        let location = location_str.map(|loc_str| {
            let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
            Location {
                city: parts.first().map(|s| s.trim().to_string()),
                state: parts.get(1).map(|s| s.trim().to_string()),
                country: Some(Country::India),
            }
        });

        // Parse skills
        let skills = detail
            .get("tagsAndSkills")
            .and_then(|v| v.as_str())
            .map(|s| {
                s.split(',')
                    .map(|skill| skill.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<String>>()
            })
            .filter(|v| !v.is_empty());

        let experience_range = detail
            .get("experienceText")
            .and_then(|v| v.as_str())
            .map(String::from);

        // AmbitionBox data for ratings
        let (company_rating, company_reviews_count) = detail
            .get("ambitionBoxData")
            .map(|ab| {
                let rating = ab.get("Rating").and_then(|v| v.as_f64());
                let reviews = ab.get("ReviewsCount").and_then(|v| v.as_u64());
                (rating, reviews)
            })
            .unwrap_or((None, None));

        let vacancy_count = detail
            .get("vacancy")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);

        let wfh_type = detail
            .get("wfhType")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let is_remote = wfh_type
            .as_deref()
            .map(|w| w == "2" || w.to_lowercase().contains("remote"))
            .unwrap_or(false)
            || input.is_remote;

        let date_posted = detail
            .get("createdDate")
            .and_then(|v| v.as_str())
            .and_then(|s| {
                // Try various date formats
                NaiveDate::parse_from_str(s, "%Y-%m-%d")
                    .or_else(|_| NaiveDate::parse_from_str(s, "%d-%m-%Y"))
                    .ok()
            });

        Some(JobPost {
            id: job_id,
            site: Site::Naukri,
            job_url,
            title,
            company_name,
            location,
            description,
            job_type: job_type_from_desc,
            compensation,
            date_posted,
            emails,
            is_remote,
            skills,
            experience_range,
            company_rating,
            company_reviews_count,
            vacancy_count,
            work_from_home_type: wfh_type,
            ..Default::default()
        })
    }
}

#[async_trait]
impl Scraper for NaukriScraper {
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
                .header("appid", "109")
                .header("systemid", "Naukri")
                .query(&params)
                .send()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                warn!("Naukri returned HTTP {}", resp.status());
                break;
            }

            let body: Value = resp
                .json()
                .await
                .map_err(|e| JobSpyError::Naukri(format!("Failed to parse response: {}", e)))?;

            let details = match body.get("jobDetails").and_then(|j| j.as_array()) {
                Some(d) if !d.is_empty() => d,
                _ => break,
            };

            for detail in details {
                if all_jobs.len() >= input.results_wanted as usize {
                    break;
                }

                if let Some(job) = self.parse_job(detail, input) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            all_jobs.push(job);
                        }
                    } else {
                        all_jobs.push(job);
                    }
                }
            }

            page += 1;
        }

        Ok(JobResponse { jobs: all_jobs })
    }
}
