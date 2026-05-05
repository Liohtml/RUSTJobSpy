use async_trait::async_trait;
use chrono::Utc;
use rquest::header::USER_AGENT;
use rquest::Client;
use rquest_util::Emulation;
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

pub struct GlassdoorScraper {
    client: Client,
    #[allow(dead_code)]
    proxies: Vec<String>,
}

impl GlassdoorScraper {
    pub fn new(proxies: Vec<String>) -> Self {
        let client = Client::builder()
            .emulation(Emulation::Chrome130)
            .cookie_store(true)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client, proxies }
    }

    fn job_type_id(jt: &JobType) -> Option<u32> {
        match jt {
            JobType::FullTime => Some(1),
            JobType::PartTime => Some(2),
            JobType::Contract => Some(3),
            JobType::Internship => Some(4),
            JobType::Temporary => Some(5),
            _ => None,
        }
    }

    fn format_description(&self, html: &str, format: &DescriptionFormat) -> String {
        match format {
            DescriptionFormat::Html => html.to_string(),
            DescriptionFormat::Markdown => html_to_markdown(html),
            DescriptionFormat::Plain => html_to_plain(html),
        }
    }

    fn parse_interval(period: &str) -> CompensationInterval {
        match period.to_uppercase().as_str() {
            "HOURLY" | "HOUR" => CompensationInterval::Hourly,
            "DAILY" | "DAY" => CompensationInterval::Daily,
            "WEEKLY" | "WEEK" => CompensationInterval::Weekly,
            "MONTHLY" | "MONTH" => CompensationInterval::Monthly,
            _ => CompensationInterval::Yearly,
        }
    }

    async fn init_csrf(&self, domain: &str) -> Result<String> {
        let init_url = format!("https://{}/Job/jobs.htm", domain);
        let resp = self
            .client
            .get(&init_url)
            .header(
                USER_AGENT,
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
            )
            .send()
            .await
            .map_err(|e| JobSpyError::Glassdoor(format!("CSRF init failed: {}", e)))?;

        // Extract CSRF token from cookies or response headers
        let cookies: Vec<_> = resp
            .cookies()
            .filter(|c| c.name().contains("csrf") || c.name().contains("gdToken") || c.name() == "GSESSIONID")
            .collect();

        // Try to find a CSRF token from cookies
        for cookie in &cookies {
            if cookie.name().contains("csrf") {
                return Ok(cookie.value().to_string());
            }
        }

        // Fallback: use a generated token
        Ok("token".to_string())
    }

    fn build_query(
        &self,
        input: &ScraperInput,
        page: u32,
    ) -> Value {
        let keyword = input.search_term.clone().unwrap_or_default();
        let location = input.location.clone().unwrap_or_default();

        let mut filters = json!({});

        if let Some(ref jt) = input.job_type {
            if let Some(id) = Self::job_type_id(jt) {
                filters["jobType"] = json!([id]);
            }
        }

        if input.is_remote {
            filters["remoteWorkType"] = json!([1]);
        }

        if input.easy_apply == Some(true) {
            filters["easyApply"] = json!(true);
        }

        if let Some(hours) = input.hours_old {
            let days = (hours / 24).max(1);
            filters["fromAge"] = json!(days);
        }

        json!({
            "operationName": "JobSearchQuery",
            "variables": {
                "keyword": keyword,
                "locationId": 0,
                "locationType": "CITY",
                "locationName": location,
                "numPerPage": 30,
                "pageCursor": page.to_string(),
                "filterParams": filters,
                "seoUrl": false
            },
            "query": "query JobSearchQuery($keyword: String, $locationId: Int, $locationType: LocationTypeEnum, $locationName: String, $numPerPage: Int, $pageCursor: String, $filterParams: FilterParamsInput, $seoUrl: Boolean) { jobListings(contextHolder: { searchParams: { keyword: $keyword, locationId: $locationId, locationType: $locationType, locationName: $locationName, numPerPage: $numPerPage, pageCursor: $pageCursor, filterParams: $filterParams, seoUrl: $seoUrl } }) { jobListings { jobview { header { jobTitle ageInDays } job { description listingId jobSource } overview { shortName } map { cityName stateAbbreviation } compensation { payHigh payLow payPeriod } } } totalJobsCount paginationCursors { cursor pageNumber } } }"
        })
    }

    fn parse_job(&self, listing: &Value, input: &ScraperInput, domain: &str) -> Option<JobPost> {
        let jobview = listing.get("jobview")?;

        let header = jobview.get("header")?;
        let title = header
            .get("jobTitle")
            .and_then(|v| v.as_str())
            .map(String::from);
        let age_days = header.get("ageInDays").and_then(|v| v.as_i64());

        let job_data = jobview.get("job")?;
        let listing_id = job_data
            .get("listingId")
            .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())));

        let desc_html = job_data
            .get("description")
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

        let job_type = description
            .as_deref()
            .map(extract_job_type)
            .unwrap_or_default();

        let company_name = jobview
            .get("overview")
            .and_then(|o| o.get("shortName"))
            .and_then(|v| v.as_str())
            .map(String::from);

        let map_data = jobview.get("map");
        let location = map_data.map(|m| Location {
            city: m.get("cityName").and_then(|v| v.as_str()).map(String::from),
            state: m
                .get("stateAbbreviation")
                .and_then(|v| v.as_str())
                .map(String::from),
            country: input.country.clone(),
        });

        let compensation = jobview.get("compensation").and_then(|c| {
            let pay_low = c.get("payLow").and_then(|v| v.as_f64());
            let pay_high = c.get("payHigh").and_then(|v| v.as_f64());
            if pay_low.is_none() && pay_high.is_none() {
                return None;
            }
            let period = c
                .get("payPeriod")
                .and_then(|v| v.as_str())
                .unwrap_or("YEARLY");
            Some(Compensation {
                interval: Some(Self::parse_interval(period)),
                min_amount: pay_low,
                max_amount: pay_high,
                currency: Some("USD".to_string()),
            })
        });

        let date_posted = age_days.and_then(|days| {
            let today = Utc::now().date_naive();
            today.checked_sub_signed(chrono::Duration::days(days))
        });

        let job_url = listing_id
            .as_ref()
            .map(|id| format!("https://{}/job-listing/?jl={}", domain, id));

        Some(JobPost {
            id: listing_id,
            site: Site::Glassdoor,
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
impl Scraper for GlassdoorScraper {
    async fn scrape(&self, input: &ScraperInput) -> Result<JobResponse> {
        let country = input.country.as_ref().unwrap_or(&Country::USA);
        let domain = country.glassdoor_domain();

        // Initialize CSRF session
        let _csrf = self.init_csrf(domain).await?;

        let mut jobs = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut page: u32 = 1;

        loop {
            if jobs.len() >= input.results_wanted as usize {
                break;
            }

            let query = self.build_query(input, page);
            let graph_url = format!("https://{}/graph", domain);

            let resp = self
                .client
                .post(&graph_url)
                .header(
                    USER_AGENT,
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
                )
                .header("Content-Type", "application/json")
                .json(&query)
                .send()
                .await
                .map_err(|e| JobSpyError::Glassdoor(format!("HTTP request failed: {}", e)))?;

            if !resp.status().is_success() {
                warn!("Glassdoor returned HTTP {}", resp.status());
                break;
            }

            let body: Value = resp
                .json()
                .await
                .map_err(|e| JobSpyError::Glassdoor(format!("Failed to parse response: {}", e)))?;

            let listings = body
                .get("data")
                .and_then(|d| d.get("jobListings"))
                .and_then(|jl| jl.get("jobListings"))
                .and_then(|l| l.as_array());

            let listings = match listings {
                Some(l) if !l.is_empty() => l,
                _ => break,
            };

            for listing in listings {
                if jobs.len() >= input.results_wanted as usize {
                    break;
                }

                if let Some(job) = self.parse_job(listing, input, domain) {
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    }
                }
            }

            page += 1;

            // Glassdoor typically maxes out at ~30 pages
            if page > 30 {
                break;
            }
        }

        Ok(JobResponse { jobs })
    }
}
