use async_trait::async_trait;
use chrono::Utc;
use rquest::header::USER_AGENT;
use rquest::Client;
use rquest_util::Emulation;
use scraper::{Html, Selector};
use serde_json::{json, Value};
use std::collections::HashSet;
use tracing::{info, warn};

use crate::browser::try_browser;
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
            .header(USER_AGENT, "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .header("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,image/apng,*/*;q=0.8")
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Accept-Encoding", "gzip, deflate, br")
            .header("sec-ch-ua", "\"Google Chrome\";v=\"131\", \"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"")
            .header("sec-ch-ua-mobile", "?0")
            .header("sec-ch-ua-platform", "\"Windows\"")
            .header("sec-fetch-dest", "document")
            .header("sec-fetch-mode", "navigate")
            .header("sec-fetch-site", "none")
            .header("sec-fetch-user", "?1")
            .header("Upgrade-Insecure-Requests", "1")
            .header("Cache-Control", "max-age=0")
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

    /// Parse jobs from rendered HTML (browser fallback)
    fn parse_jobs_from_rendered_html(&self, html_str: &str, input: &ScraperInput, domain: &str) -> Vec<JobPost> {
        let document = Html::parse_document(html_str);
        let mut jobs = Vec::new();

        let card_sel = Selector::parse(
            "li[data-test=\"jobListing\"], div[class*=\"JobsList_jobListItem\"], li[class*=\"JobsList\"]"
        ).unwrap();
        let title_sel = Selector::parse(
            "a[data-test=\"job-title\"], a[class*=\"JobCard_jobTitle\"], a[class*=\"jobTitle\"]"
        ).unwrap();
        let company_sel = Selector::parse(
            "span[data-test=\"emp-name\"], span[class*=\"EmployerProfile_compactEmployerName\"], span[class*=\"companyName\"]"
        ).unwrap();
        let location_sel = Selector::parse(
            "span[data-test=\"emp-location\"], span[class*=\"JobCard_location\"], span[class*=\"location\"]"
        ).unwrap();
        let salary_sel = Selector::parse(
            "span[class*=\"JobCard_salaryEstimate\"], span[data-test=\"detailSalary\"], div[class*=\"salary\"]"
        ).unwrap();

        for card in document.select(&card_sel) {
            let title = card.select(&title_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|t| !t.is_empty());

            if title.is_none() {
                continue;
            }

            let job_url = card.select(&title_sel).next()
                .and_then(|e| e.value().attr("href"))
                .map(|h| {
                    if h.starts_with("http") { h.to_string() }
                    else { format!("https://{}{}", domain, h) }
                });

            let company_name = card.select(&company_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            let location_text = card.select(&location_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string())
                .filter(|s| !s.is_empty());

            let location = location_text.map(|loc_str| {
                let parts: Vec<&str> = loc_str.splitn(2, ',').collect();
                Location {
                    city: parts.first().map(|s| s.trim().to_string()),
                    state: parts.get(1).map(|s| s.trim().to_string()),
                    country: input.country.clone(),
                }
            });

            let _salary_text = card.select(&salary_sel).next()
                .map(|e| e.text().collect::<String>().trim().to_string());

            let id = job_url.as_deref()
                .and_then(|u| u.split("jl=").last().or_else(|| u.split('/').last()))
                .map(String::from);

            jobs.push(JobPost {
                id,
                site: Site::Glassdoor,
                job_url,
                title,
                company_name,
                location,
                is_remote: input.is_remote,
                ..Default::default()
            });
        }

        jobs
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
                .header(USER_AGENT, "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
                .header("Content-Type", "application/json")
                .header("Accept", "application/json, text/plain, */*")
                .header("Accept-Language", "en-US,en;q=0.9")
                .header("Accept-Encoding", "gzip, deflate, br")
                .header("sec-ch-ua", "\"Google Chrome\";v=\"131\", \"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"")
                .header("sec-ch-ua-mobile", "?0")
                .header("sec-ch-ua-platform", "\"Windows\"")
                .header("sec-fetch-dest", "empty")
                .header("sec-fetch-mode", "cors")
                .header("sec-fetch-site", "same-origin")
                .header("Origin", format!("https://{}", domain))
                .header("Referer", format!("https://{}/Job/jobs.htm", domain))
                .header("Cache-Control", "max-age=0")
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

        // Browser fallback: if HTTP/GraphQL approach returned no jobs, try headless Chrome
        if jobs.is_empty() {
            info!("Glassdoor: no jobs from API, falling back to headless browser");
            let search_url = format!(
                "https://{}/Job/jobs.htm?sc.keyword={}",
                domain,
                urlencoding::encode(input.search_term.as_deref().unwrap_or(""))
            );
            let browser_result = tokio::task::spawn_blocking(move || {
                let browser = try_browser()?;
                browser.fetch_rendered_html(
                    &search_url,
                    Some("li[data-test=\"jobListing\"], div[class*=\"JobsList_jobListItem\"]"),
                    5,
                ).ok()
            }).await;

            if let Ok(Some(html)) = browser_result {
                let browser_jobs = self.parse_jobs_from_rendered_html(&html, input, domain);
                info!("Glassdoor: browser fallback found {} jobs", browser_jobs.len());
                for job in browser_jobs {
                    if jobs.len() >= input.results_wanted as usize {
                        break;
                    }
                    if let Some(ref id) = job.id {
                        if seen_ids.insert(id.clone()) {
                            jobs.push(job);
                        }
                    } else {
                        jobs.push(job);
                    }
                }
            }
        }

        Ok(JobResponse { jobs })
    }
}
